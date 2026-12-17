//! Application state and behaviour (everything that is not pure rendering).

use crate::http::{self, Response};
use crate::io;
use crate::model::*;
use crate::plugins;
use crate::script;
use crate::ui::Pal;
use gpui::Point;
use gpui::*;
use gpui_component::input::{EditorState, InputEvent, InputState};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

actions!(
    insomnia,
    [
        SendRequest,
        NewRequest,
        NewFolder,
        FocusUrl,
        OpenSettings,
        ToggleSidebar,
        DuplicateRequest,
        CloseOverlay,
        GoDashboard,
        Quit
    ]
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReqTab {
    Body,
    Auth,
    Query,
    Headers,
    Scripts,
    Docs,
    Proto,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RespTab {
    Preview,
    Headers,
    Cookies,
    Timeline,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KvKind {
    Params,
    Headers,
    Form,
}

pub struct KvRow {
    pub id: String,
    pub name: Entity<InputState>,
    pub value: Entity<InputState>,
    pub desc: Entity<InputState>,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub enum MenuAction {
    SetMethod(String),
    SetBody(BodyKind),
    SetAuth(AuthKind),
    SetApiKeyIn(String),
    SetOAuthGrant(String),
    SelectEnv(Option<String>),
    EditEnvs,
    ItemRename(String),
    ItemDuplicate(String),
    ItemDelete(String),
    ItemCopyCurl(String),
    ItemGenerateCode(String),
    SendNow,
    GenerateCode,
    SetPreview(bool),
    SaveResponse,
    ShowHistory(usize),
    AddCert,
    MockToggle,
    PluginsOpen,
    PluginsExample,
    GrpcLoad,
    GrpcPick,
    GrpcSelect(usize),
    GitRun(&'static str),
    MockPort(i32),
    AddMockRoute,
    DeleteMockRoute(String),
    ToggleMockRoute(String),
    DeleteCert(String),
    ToggleCert(String),
    PickFile(usize),
    SendDelay,
    SendRepeat,
    StopRepeat,
    ItemToggle(String),
    NewRequestIn(Option<String>, ReqProto),
    NewFolderIn(Option<String>),
    WsRename(String),
    WsDuplicate(String),
    WsExport(String),
    WsDelete(String),
    NewWorkspace,
    ImportDialog,
    ImportClipboard,
    PrettifyBody,
    CopyResponse,
    CopyCurl,
    ClearCookies,
    DeleteCookie(usize),
    DeleteEnv(String),
    CollapseAll,
    ExpandAll,
}

#[derive(Clone, Debug)]
pub struct MenuItemDef {
    pub label: String,
    pub action: MenuAction,
    pub danger: bool,
    pub checked: bool,
    pub separator_before: bool,
}

impl MenuItemDef {
    pub fn new(label: impl Into<String>, action: MenuAction) -> Self {
        MenuItemDef {
            label: label.into(),
            action,
            danger: false,
            checked: false,
            separator_before: false,
        }
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn checked(mut self, c: bool) -> Self {
        self.checked = c;
        self
    }
    pub fn sep(mut self) -> Self {
        self.separator_before = true;
        self
    }
}

pub struct MenuState {
    pub pos: Point<Pixels>,
    pub items: Vec<MenuItemDef>,
    pub min_width: f32,
}

#[derive(Clone, Debug)]
pub enum NameKind {
    NewWorkspace,
    RenameWorkspace(String),
    NewRequest(Option<String>, ReqProto),
    NewFolder(Option<String>),
    RenameItem(String),
    NewEnv,
    RenameEnv(String),
    SendDelay,
    SendRepeat,
}

#[derive(Clone, Debug)]
pub enum Modal {
    Name(NameKind),
    Env,
    Cookies,
    Settings,
    Import,
    Text(String),
    Code(String),
    Certs,
    Mock,
    Runner,
    Git,
    Confirm(String, MenuAction),
    About,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Drag {
    Sidebar,
    Pane,
}

#[derive(Clone, Debug)]
pub struct RunRow {
    pub name: String,
    pub method: String,
    pub status: u16,
    pub ms: u128,
    pub pass: usize,
    pub fail: usize,
    pub error: Option<String>,
}

/// The `{{` variable popup under the URL field.
#[derive(Clone, Debug)]
pub struct Autocomplete {
    pub items: Vec<String>,
    pub sel: usize,
    /// byte offset of the `{{` being completed
    pub start: usize,
}

/// Turn every complete `{{ var }}` / `{% tag %}` in `text` into an inline pill. Undefined variables get a
/// "missing" id so they can be drawn in the danger colour.
pub fn pillify(text: &str, env: &serde_json::Value) -> gpui_component::input::InputContent {
    use gpui_component::input::{InlineToken, InputContent};
    let mut content = InputContent::new(text.to_string());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let (rel, is_tag) = match (rest.find("{{"), rest.find("{%")) {
            (None, None) => break,
            (Some(a), None) => (a, false),
            (None, Some(b)) => (b, true),
            (Some(a), Some(b)) => {
                if a <= b {
                    (a, false)
                } else {
                    (b, true)
                }
            }
        };
        let start = at + rel;
        let close = if is_tag { "%}" } else { "}}" };
        let Some(end_rel) = text[start + 2..].find(close) else {
            break;
        };
        let end = start + 2 + end_rel + 2;
        let src = &text[start..end];
        let inner = text[start + 2..start + 2 + end_rel].trim();
        if !inner.is_empty() && !src.chars().any(|c| c.is_control()) {
            let defined = is_tag || interpolate(src, env) != src;
            let label = if is_tag {
                inner.to_string()
            } else {
                inner.strip_prefix("_.").unwrap_or(inner).to_string()
            };
            let id = if defined { "ok" } else { "missing" };
            let tok = InlineToken::new(id, src.to_string()).with_label(label);
            if let Ok(c) = content.clone().with_token(start..end, tok) {
                content = c;
            }
        }
        at = end;
    }
    content
}

/// Dotted paths of every leaf/branch in an environment object, as `_.a.b`.
fn env_paths(v: &serde_json::Value, prefix: &str, depth: usize, out: &mut Vec<String>) {
    if let serde_json::Value::Object(m) = v {
        for (k, val) in m {
            let path = if prefix.is_empty() {
                format!("_.{k}")
            } else {
                format!("{prefix}.{k}")
            };
            out.push(path.clone());
            if depth < 3 {
                env_paths(val, &path, depth + 1, out);
            }
        }
    }
}

pub struct Insomnia {
    pub data: Data,
    pub cur_ws: Option<String>,
    pub pal: Pal,

    // dashboard
    pub dash_filter: Entity<InputState>,

    // workspace chrome
    pub filter: Entity<InputState>,
    pub sidebar_visible: bool,
    pub tabs: Vec<String>,
    pub blanks: Vec<KvRow>,
    pub show_desc: bool,
    pub bulk: bool,
    pub bulk_editor: Entity<EditorState>,
    pub path_rows: Vec<(String, Entity<InputState>)>,
    pub path_subs: Vec<Subscription>,
    pub resp_filter: Entity<InputState>,

    // active request editors
    pub url: Entity<InputState>,
    pub body: Entity<EditorState>,
    pub gql_vars: Entity<EditorState>,
    pub docs: Entity<EditorState>,
    pub pre_script: Entity<EditorState>,
    pub post_script: Entity<EditorState>,
    pub script_post: bool,
    pub auth_a: Entity<InputState>,
    pub auth_b: Entity<InputState>,
    pub auth_c: Entity<InputState>,
    pub auth_d: Entity<InputState>,
    pub auth_e: Entity<InputState>,
    pub auth_f: Entity<InputState>,
    pub params: Vec<KvRow>,
    pub headers: Vec<KvRow>,
    pub form: Vec<KvRow>,
    pub loaded_req: Option<String>,
    pub req_tab: ReqTab,
    pub resp_tab: RespTab,
    pub resp_raw: bool,
    pub resp_view: Entity<EditorState>,

    // responses
    pub responses: HashMap<String, Response>,
    pub sending: HashSet<String>,
    pub send_gen: HashMap<String, u64>,
    pub history: HashMap<String, Vec<Response>>,
    pub repeat_gen: u64,
    pub repeat_secs: Option<u64>,

    // overlays
    pub menu: Option<MenuState>,
    pub modal: Option<Modal>,
    pub modal_input: Entity<InputState>,
    pub proxy_input: Entity<InputState>,
    pub cert_inputs: Vec<Entity<InputState>>,
    pub mock_inputs: Vec<Entity<InputState>>,
    pub mock: Option<crate::mock::MockServer>,
    /// live WebSocket connections, by request id
    pub ws_conns: HashMap<String, crate::ws::WsConn>,
    /// gRPC: `.proto` path input of the active request
    pub grpc_input: Entity<InputState>,
    pub ac: Option<Autocomplete>,
    /// compiled protos by path (descriptor pool + methods) or the compile error
    pub grpc_cache: HashMap<String, Result<(prost_reflect::DescriptorPool, Vec<crate::grpc::MethodInfo>), String>>,
    pub grpc_busy: HashSet<String>,
    /// last gRPC result per request: (status line, body text, is_error)
    pub grpc_results: HashMap<String, (String, String, bool)>,
    pub runner: Vec<RunRow>,
    pub runner_running: bool,
    pub runner_gen: u64,
    pub git_inputs: Vec<Entity<InputState>>,
    pub git_log: String,
    pub noproxy_input: Entity<InputState>,
    pub modal_editor: Entity<EditorState>,
    pub env_sel: Option<String>, // None = base env
    pub env_error: Option<String>,
    pub code_lang: usize,
    pub toast: Option<String>,
    pub toast_gen: u64,
    pub drag: Option<Drag>,

    pub subs: Vec<Subscription>,
    pub row_subs: Vec<Subscription>,
    pub focus: FocusHandle,
}

pub struct DragItem {
    pub id: String,
    pub label: String,
}

impl Render for DragItem {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .bg(rgb(0x7d69cb))
            .text_color(rgb(0xffffff))
            .text_sm()
            .child(self.label.clone())
    }
}

impl Insomnia {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (mut data, startup_notice) = Data::load();
        let sys_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let pal0 = Pal::by_name(&effective_theme(&data.settings, sys_dark));
        let dark = pal0.dark;
        if data.workspaces.is_empty() {
            data = seed_data(data);
        }
        gpui_component::Theme::change(
            if dark {
                gpui_component::ThemeMode::Dark
            } else {
                gpui_component::ThemeMode::Light
            },
            Some(window),
            cx,
        );
        apply_theme(&pal0, cx);

        let input = |cx: &mut Context<Self>, window: &mut Window, ph: &str| {
            let ph = ph.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph))
        };
        let editor = |cx: &mut Context<Self>, window: &mut Window, lang: &str, ro: bool| {
            let lang = lang.to_string();
            cx.new(|cx| {
                let mut e = EditorState::new(window, cx).language(lang).searchable(true);
                let _ = ro;
                e = e.line_number(true);
                e
            })
        };

        let dash_filter = input(cx, window, "Filter collections…");
        let resp_filter = input(cx, window, "$.store.books[*].author");
        let filter = input(cx, window, "Filter");
        let url = input(cx, window, "https://api.example.com/path");
        let auth_a = input(cx, window, "");
        let auth_b = input(cx, window, "");
        let auth_c = input(cx, window, "");
        let auth_d = input(cx, window, "");
        let auth_e = input(cx, window, "");
        let auth_f = input(cx, window, "");
        let modal_input = input(cx, window, "Name");
        let proxy_input = input(cx, window, "http://host:port");
        let grpc_input = input(cx, window, "/path/to/service.proto");
        let git_inputs = vec![
            input(cx, window, "Path to a local git repository"),
            input(cx, window, "Commit message"),
        ];
        let mock_inputs = vec![
            input(cx, window, "GET"),
            input(cx, window, "/path/:id"),
            input(cx, window, "200"),
        ];
        let cert_inputs = vec![
            input(
                cx,
                window,
                "Path to a CA bundle (PEM) trusted for every request in this collection",
            ),
            input(cx, window, "Host, e.g. api.example.com or *.corp.net:8443"),
            input(cx, window, "Certificate file (PEM)"),
            input(cx, window, "Private key file (PEM)"),
        ];
        let noproxy_input = input(cx, window, "localhost,127.0.0.1");
        let body = editor(cx, window, "json", false);
        let gql_vars = editor(cx, window, "json", false);
        let docs = editor(cx, window, "markdown", false);
        let pre_script = editor(cx, window, "javascript", false);
        let post_script = editor(cx, window, "javascript", false);
        let resp_view = editor(cx, window, "json", true);
        let modal_editor = editor(cx, window, "json", false);
        let bulk_editor = editor(cx, window, "plaintext", false);

        let mut app = Insomnia {
            pal: pal0,
            data,
            cur_ws: None,
            dash_filter,
            filter,
            sidebar_visible: true,
            tabs: vec![],
            blanks: vec![],
            show_desc: false,
            bulk: false,
            bulk_editor,
            path_rows: vec![],
            path_subs: vec![],
            resp_filter,
            url,
            body,
            gql_vars,
            docs,
            pre_script,
            post_script,
            script_post: false,
            auth_a,
            auth_b,
            auth_c,
            auth_d,
            auth_e,
            auth_f,
            params: vec![],
            headers: vec![],
            form: vec![],
            loaded_req: None,
            req_tab: ReqTab::Body,
            resp_tab: RespTab::Preview,
            resp_raw: false,
            resp_view,
            responses: HashMap::new(),
            sending: HashSet::new(),
            send_gen: HashMap::new(),
            history: HashMap::new(),
            repeat_gen: 0,
            repeat_secs: None,
            menu: None,
            modal: None,
            modal_input,
            proxy_input,
            cert_inputs,
            mock_inputs,
            mock: None,
            ws_conns: HashMap::new(),
            grpc_input,
            ac: None,
            grpc_cache: HashMap::new(),
            grpc_busy: HashSet::new(),
            grpc_results: HashMap::new(),
            runner: vec![],
            runner_running: false,
            runner_gen: 0,
            git_inputs,
            git_log: String::new(),
            noproxy_input,
            modal_editor,
            code_lang: 0,
            env_sel: None,
            env_error: None,
            toast: startup_notice,
            toast_gen: 0,
            drag: None,
            subs: vec![],
            row_subs: vec![],
            focus: cx.focus_handle(),
        };
        for _ in 0..3 {
            let blank = app.make_row(&Pair::new("", ""), window, cx);
            app.blanks.push(blank);
        }
        app.wire(window, cx);
        app
    }

    /// Subscribe to the long-lived editors.
    fn wire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity();
        let sub = window.observe_window_appearance(move |window, cx| {
            me.update(cx, |this, cx| {
                if this.data.settings.auto_theme {
                    this.refresh_theme(window, cx);
                }
            });
        });
        self.subs.push(sub);
        for e in [
            &self.url,
            &self.auth_a,
            &self.auth_b,
            &self.auth_c,
            &self.auth_d,
            &self.auth_e,
            &self.auth_f,
        ] {
            let is_url = e.entity_id() == self.url.entity_id();
            let s = cx.subscribe_in(e, window, move |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    if is_url {
                        this.sync_path_rows(window, cx);
                        this.refresh_url_pills(cx);
                        this.update_autocomplete(cx);
                    }
                    this.on_edit(cx)
                }
                InputEvent::PressEnter { .. } if is_url => this.send(window, cx),
                _ => {}
            });
            self.subs.push(s);
        }
        for e in [
            &self.body,
            &self.gql_vars,
            &self.docs,
            &self.pre_script,
            &self.post_script,
        ] {
            let s = cx.subscribe_in(e, window, |this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.on_edit(cx);
                }
            });
            self.subs.push(s);
        }
        for kind_idx in 0..3usize {
            let kind = [KvKind::Params, KvKind::Headers, KvKind::Form][kind_idx];
            for which in 0..2usize {
                let e = if which == 0 {
                    self.blanks[kind_idx].name.clone()
                } else {
                    self.blanks[kind_idx].value.clone()
                };
                let s = cx.subscribe_in(&e, window, move |this, _, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.promote_blank(kind, which, window, cx);
                    }
                });
                self.subs.push(s);
            }
        }
        let s = cx.subscribe_in(&self.bulk_editor, window, |this, _, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change) {
                this.on_bulk_change(cx);
            }
        });
        self.subs.push(s);
        let s = cx.subscribe_in(&self.resp_filter, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::Change) {
                this.show_response(window, cx);
                cx.notify();
            }
        });
        self.subs.push(s);
        for e in [&self.filter, &self.dash_filter] {
            let s = cx.subscribe_in(e, window, |_this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.subs.push(s);
        }
        let s = cx.subscribe_in(
            &self.cert_inputs[0].clone(),
            window,
            |this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.save_ca(cx);
                }
            },
        );
        self.subs.push(s);
        let s = cx.subscribe_in(
            &self.grpc_input.clone(),
            window,
            |this, _, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => this.on_edit(cx),
                InputEvent::PressEnter { .. } => this.grpc_load(w, cx),
                _ => {}
            },
        );
        self.subs.push(s);
        for which in 0..2 {
            let ent = if which == 0 {
                self.proxy_input.clone()
            } else {
                self.noproxy_input.clone()
            };
            let s = cx.subscribe_in(&ent, window, move |this, st, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().to_string();
                    if which == 0 {
                        this.data.settings.proxy = v
                    } else {
                        this.data.settings.no_proxy = v
                    }
                    this.data.save();
                }
            });
            self.subs.push(s);
        }
        let s = cx.subscribe_in(&self.modal_input, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.confirm_modal(window, cx);
            }
        });
        self.subs.push(s);
        let s = cx.subscribe_in(&self.modal_editor, window, |this, _, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change) {
                this.on_modal_editor_change(cx);
            }
        });
        self.subs.push(s);
    }

    // ---- accessors -------------------------------------------------------

    pub fn ws(&self) -> Option<&Workspace> {
        let id = self.cur_ws.as_ref()?;
        self.data.workspaces.iter().find(|w| &w.id == id)
    }
    pub fn ws_mut(&mut self) -> Option<&mut Workspace> {
        let id = self.cur_ws.clone()?;
        self.data.workspaces.iter_mut().find(|w| w.id == id)
    }
    pub fn active_id(&self) -> Option<String> {
        self.ws().and_then(|w| w.active_request.clone())
    }
    pub fn active_req(&self) -> Option<&RequestData> {
        let w = self.ws()?;
        w.item(w.active_request.as_ref()?)?.req()
    }
    pub fn save(&mut self) {
        if let Some(w) = self.ws_mut() {
            w.updated = now_secs();
        }
        self.data.save();
    }
    pub fn env_value(&self) -> serde_json::Value {
        match self.ws() {
            Some(w) => {
                let sub = w
                    .active_env
                    .as_ref()
                    .and_then(|id| w.environments.iter().find(|e| &e.id == id))
                    .map(|e| e.data.as_str());
                merged_env(&w.base_env, sub)
            }
            None => serde_json::json!({}),
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(msg.into());
        self.toast_gen += 1;
        let gen_ = self.toast_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(2600)).await;
            let _ = this.update(cx, |t, cx| {
                if t.toast_gen == gen_ {
                    t.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    // ---- navigation ------------------------------------------------------

    pub fn open_workspace(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.cur_ws = Some(id.to_string());
        self.tabs.clear();
        self.loaded_req = None;
        self.menu = None;
        self.modal = None;
        let active = self.active_id();
        match active {
            Some(a) if self.ws().and_then(|w| w.item(&a)).is_some() => self.select_request(&a, window, cx),
            _ => {
                if let Some(w) = self.ws_mut() {
                    w.active_request = None;
                }
                self.clear_editors(window, cx);
            }
        }
        cx.notify();
    }

    pub fn go_dashboard(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        self.save();
        self.cur_ws = None;
        self.menu = None;
        self.modal = None;
        cx.notify();
    }

    fn clear_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.loaded_req = None;
        self.url.update(cx, |s, cx| s.set_value("", window, cx));
        self.body.update(cx, |s, cx| s.set_value("", window, cx));
        self.params.clear();
        self.headers.clear();
        self.form.clear();
        self.row_subs.clear();
        self.show_response(window, cx);
    }

    pub fn select_request(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.loaded_req.as_deref() == Some(id) {
            return;
        }
        self.commit(cx);
        let Some(w) = self.ws_mut() else { return };
        let Some(item) = w.item(id) else { return };
        if item.is_folder() {
            return;
        }
        w.active_request = Some(id.to_string());
        if !self.tabs.iter().any(|t| t == id) {
            self.tabs.push(id.to_string());
        }
        self.load_request(window, cx);
        self.data.save();
        cx.notify();
    }

    pub fn close_tab(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let pos = self.tabs.iter().position(|t| t == id);
        self.tabs.retain(|t| t != id);
        if self.active_id().as_deref() == Some(id) {
            let next = pos.and_then(|p| {
                self.tabs
                    .get(p.saturating_sub(if p >= self.tabs.len() { 1 } else { 0 }))
                    .cloned()
            });
            self.commit(cx);
            if let Some(w) = self.ws_mut() {
                w.active_request = next.clone();
            }
            self.loaded_req = None;
            if next.is_some() {
                self.load_request(window, cx);
            } else {
                self.clear_editors(window, cx);
            }
        }
        self.data.save();
        cx.notify();
    }

    /// Populate editors from the active request.
    pub fn load_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            self.clear_editors(window, cx);
            return;
        };
        let Some(r) = self.active_req().cloned() else {
            self.clear_editors(window, cx);
            return;
        };
        self.loaded_req = Some(id);
        self.url.update(cx, |s, cx| s.set_value(r.url.clone(), window, cx));
        self.ac = None;
        self.refresh_url_pills(cx);
        let lang = match r.proto {
            ReqProto::Http => r.body_kind.language(),
            ReqProto::Grpc => "json",
            ReqProto::Ws => "plaintext",
        };
        self.body.update(cx, |s, cx| {
            s.set_value(r.body_text.clone(), window, cx);
            s.set_highlighter(lang, cx);
        });
        self.grpc_input
            .update(cx, |s, cx| s.set_value(r.grpc_proto.clone(), window, cx));
        if r.proto == ReqProto::Grpc {
            self.grpc_ensure(&r.grpc_proto);
        }
        // keep the selected tab valid for this request type
        let ok = match r.proto {
            ReqProto::Http => self.req_tab != ReqTab::Proto,
            ReqProto::Ws => matches!(self.req_tab, ReqTab::Body | ReqTab::Headers | ReqTab::Docs),
            ReqProto::Grpc => matches!(
                self.req_tab,
                ReqTab::Body | ReqTab::Headers | ReqTab::Docs | ReqTab::Proto
            ),
        };
        if !ok {
            self.req_tab = if r.proto == ReqProto::Grpc && r.grpc_method.is_empty() {
                ReqTab::Proto
            } else {
                ReqTab::Body
            };
        }
        self.gql_vars
            .update(cx, |s, cx| s.set_value(r.body_vars.clone(), window, cx));
        self.docs
            .update(cx, |s, cx| s.set_value(r.description.clone(), window, cx));
        self.pre_script
            .update(cx, |s, cx| s.set_value(r.pre_script.clone(), window, cx));
        self.post_script
            .update(cx, |s, cx| s.set_value(r.post_script.clone(), window, cx));
        self.load_auth(&r.auth, window, cx);
        self.params = self.make_rows(&r.params, window, cx);
        self.headers = self.make_rows(&r.headers, window, cx);
        self.form = self.make_rows(&r.body_form, window, cx);
        self.rebuild_row_subs(window, cx);
        self.bulk = false;
        self.path_rows.clear();
        self.sync_path_rows(window, cx);
        self.show_response(window, cx);
    }

    fn load_auth(&mut self, a: &Auth, window: &mut Window, cx: &mut Context<Self>) {
        self.auth_a.update(cx, |s, cx| s.set_value(a.a.clone(), window, cx));
        self.auth_b.update(cx, |s, cx| s.set_value(a.b.clone(), window, cx));
        self.auth_c.update(cx, |s, cx| s.set_value(a.c.clone(), window, cx));
        self.auth_d.update(cx, |s, cx| s.set_value(a.d.clone(), window, cx));
        self.auth_e.update(cx, |s, cx| s.set_value(a.e.clone(), window, cx));
        self.auth_f.update(cx, |s, cx| s.set_value(a.f.clone(), window, cx));
    }

    pub fn make_rows(&mut self, pairs: &[Pair], window: &mut Window, cx: &mut Context<Self>) -> Vec<KvRow> {
        pairs.iter().map(|p| self.make_row(p, window, cx)).collect()
    }

    fn make_row(&mut self, p: &Pair, window: &mut Window, cx: &mut Context<Self>) -> KvRow {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Name")
                .default_value(p.name.clone())
        });
        let value = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Value")
                .default_value(p.value.clone())
        });
        let desc = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Description")
                .default_value(p.description.clone())
        });
        KvRow {
            id: p.id.clone(),
            name,
            value,
            desc,
            enabled: p.enabled,
        }
    }

    pub fn rebuild_row_subs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.row_subs.clear();
        let mut ents = vec![];
        for r in self.params.iter().chain(self.headers.iter()).chain(self.form.iter()) {
            ents.push(r.name.clone());
            ents.push(r.value.clone());
            ents.push(r.desc.clone());
        }
        for e in ents {
            let s = cx.subscribe_in(&e, window, |this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.on_edit(cx);
                }
            });
            self.row_subs.push(s);
        }
    }

    /// Keep one value input per `:name` path segment in the URL.
    pub fn sync_path_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().to_string();
        let names = path_param_names(&url);
        let saved: Vec<Pair> = self.active_req().map(|r| r.path_params.clone()).unwrap_or_default();
        let mut rows: Vec<(String, Entity<InputState>)> = vec![];
        for n in &names {
            if let Some(existing) = self.path_rows.iter().find(|(x, _)| x == n) {
                rows.push(existing.clone());
            } else {
                let v = saved
                    .iter()
                    .find(|p| &p.name == n)
                    .map(|p| p.value.clone())
                    .unwrap_or_default();
                let e = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("Parameter value")
                        .default_value(v)
                });
                rows.push((n.clone(), e));
            }
        }
        let changed = rows.len() != self.path_rows.len()
            || rows
                .iter()
                .zip(self.path_rows.iter())
                .any(|(a, b)| a.1.entity_id() != b.1.entity_id());
        self.path_rows = rows;
        if changed {
            self.path_subs.clear();
            let ents: Vec<_> = self.path_rows.iter().map(|(_, e)| e.clone()).collect();
            for e in ents {
                let s = cx.subscribe_in(&e, window, |this, _, ev: &InputEvent, _w, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.on_edit(cx);
                    }
                });
                self.path_subs.push(s);
            }
            cx.notify();
        }
    }

    /// Typing into the trailing blank row turns it into a real row.
    pub fn promote_blank(&mut self, kind: KvKind, which: usize, window: &mut Window, cx: &mut Context<Self>) {
        let idx = match kind {
            KvKind::Params => 0,
            KvKind::Headers => 1,
            KvKind::Form => 2,
        };
        let (bn, bv) = (self.blanks[idx].name.clone(), self.blanks[idx].value.clone());
        let name = bn.read(cx).value().to_string();
        let value = bv.read(cx).value().to_string();
        if name.is_empty() && value.is_empty() {
            return;
        }
        let row = self.make_row(&Pair::new(&name, &value), window, cx);
        let focus = if which == 0 {
            row.name.clone()
        } else {
            row.value.clone()
        };
        self.rows_mut(kind).push(row);
        bn.update(cx, |s, cx| s.set_value("", window, cx));
        bv.update(cx, |s, cx| s.set_value("", window, cx));
        self.rebuild_row_subs(window, cx);
        focus.update(cx, |s, cx| s.focus(window, cx));
        self.on_edit(cx);
        cx.notify();
    }

    pub fn delete_all_rows(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        self.rows_mut(kind).clear();
        self.rebuild_row_subs(window, cx);
        self.on_edit(cx);
    }

    /// Switch between the table and the `name: value` bulk editor.
    pub fn toggle_bulk(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        if !self.bulk {
            self.commit(cx);
            let text = self
                .read_rows(kind, cx)
                .iter()
                .map(|p| format!("{}{}: {}", if p.enabled { "" } else { "//" }, p.name, p.value))
                .collect::<Vec<_>>()
                .join("\n");
            self.bulk_editor.update(cx, |s, cx| s.set_value(text, window, cx));
            self.bulk = true;
        } else {
            self.bulk = false;
            if let Some(r) = self.active_req().cloned() {
                let pairs = if kind == KvKind::Params { r.params } else { r.headers };
                let rows = self.make_rows(&pairs, window, cx);
                *self.rows_mut(kind) = rows;
                self.rebuild_row_subs(window, cx);
            }
        }
        cx.notify();
    }

    fn on_bulk_change(&mut self, cx: &mut Context<Self>) {
        if !self.bulk {
            return;
        }
        let kind = if self.req_tab == ReqTab::Headers {
            KvKind::Headers
        } else {
            KvKind::Params
        };
        let text = self.bulk_editor.read(cx).value().to_string();
        let old: Vec<Pair> = self
            .active_req()
            .map(|r| {
                if kind == KvKind::Params {
                    r.params.clone()
                } else {
                    r.headers.clone()
                }
            })
            .unwrap_or_default();
        let mut pairs = vec![];
        for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let (enabled, line) = match line.strip_prefix("//") {
                Some(l) => (false, l),
                None => (true, line),
            };
            let (n, v) = line.split_once(':').unwrap_or((line, ""));
            let mut p = Pair::new(n.trim(), v.trim());
            p.enabled = enabled;
            if let Some(o) = old.get(i) {
                p.id = o.id.clone();
                p.description = o.description.clone();
            }
            pairs.push(p);
        }
        if let Some(id) = self.active_id()
            && let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| i.req_mut())
        {
            if kind == KvKind::Params {
                r.params = pairs;
            } else {
                r.headers = pairs;
            }
        }
        self.data.save();
        cx.notify();
    }

    /// "Import from URL": move the URL's query string into the params table.
    pub fn import_query_from_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().to_string();
        let Some((base, q)) = url.split_once('?') else {
            self.toast("The URL has no query string", cx);
            return;
        };
        let (base, q) = (base.to_string(), q.split('#').next().unwrap_or("").to_string());
        for kv in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            let row = self.make_row(&Pair::new(k, v), window, cx);
            self.params.push(row);
        }
        self.url.update(cx, |s, cx| s.set_value(base, window, cx));
        self.rebuild_row_subs(window, cx);
        self.on_edit(cx);
    }

    pub fn rows_mut(&mut self, kind: KvKind) -> &mut Vec<KvRow> {
        match kind {
            KvKind::Params => &mut self.params,
            KvKind::Headers => &mut self.headers,
            KvKind::Form => &mut self.form,
        }
    }
    pub fn rows(&self, kind: KvKind) -> &Vec<KvRow> {
        match kind {
            KvKind::Params => &self.params,
            KvKind::Headers => &self.headers,
            KvKind::Form => &self.form,
        }
    }

    pub fn add_row(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.make_row(&Pair::new("", ""), window, cx);
        let focus = row.name.clone();
        self.rows_mut(kind).push(row);
        self.rebuild_row_subs(window, cx);
        focus.update(cx, |s, cx| s.focus(window, cx));
        self.on_edit(cx);
        cx.notify();
    }

    pub fn remove_row(&mut self, kind: KvKind, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows_mut(kind);
        if idx < rows.len() {
            rows.remove(idx);
        }
        self.rebuild_row_subs(window, cx);
        self.on_edit(cx);
        cx.notify();
    }

    pub fn toggle_row(&mut self, kind: KvKind, idx: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.rows_mut(kind).get_mut(idx) {
            r.enabled = !r.enabled;
        }
        self.on_edit(cx);
        cx.notify();
    }

    fn read_rows(&self, kind: KvKind, cx: &App) -> Vec<Pair> {
        self.rows(kind)
            .iter()
            .map(|r| Pair {
                id: r.id.clone(),
                name: r.name.read(cx).value().to_string(),
                value: r.value.read(cx).value().to_string(),
                enabled: r.enabled,
                description: r.desc.read(cx).value().to_string(),
            })
            .collect()
    }

    /// Called whenever an editor changes.
    /// Re-derive the variable pills of the URL field from its text.
    pub fn refresh_url_pills(&mut self, cx: &mut Context<Self>) {
        let text = self.url.read(cx).value().to_string();
        let content = pillify(&text, &self.env_value());
        self.url.update(cx, |s, cx| {
            let _ = s.set_tokens(content, cx);
        });
    }

    /// Offer environment variables while the cursor sits inside an unfinished `{{`.
    pub fn update_autocomplete(&mut self, cx: &mut Context<Self>) {
        let text = self.url.read(cx).value().to_string();
        let cursor = self.url.read(cx).cursor().min(text.len());
        let before = &text[..cursor];
        let ac = (|| {
            let start = before.rfind("{{")?;
            if before[start..].contains("}}") {
                return None;
            }
            let query = before[start + 2..].trim().trim_start_matches("_.").to_lowercase();
            let mut all = vec![];
            env_paths(&self.env_value(), "", 0, &mut all);
            all.sort();
            let items: Vec<String> = all
                .into_iter()
                .filter(|p| p.trim_start_matches("_.").to_lowercase().contains(&query))
                .take(8)
                .collect();
            (!items.is_empty()).then_some(Autocomplete { items, sel: 0, start })
        })();
        self.ac = ac;
        cx.notify();
    }

    /// Insert the chosen variable in place of the unfinished `{{ …`.
    pub fn accept_autocomplete(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ac) = self.ac.take() else { return };
        let Some(name) = ac.items.get(i).cloned() else { return };
        let text = self.url.read(cx).value().to_string();
        let cursor = self.url.read(cx).cursor().min(text.len());
        if ac.start > cursor {
            return;
        }
        let ins = format!("{{{{ {name} }}}}");
        let after = text[cursor..].strip_prefix("}}").unwrap_or(&text[cursor..]);
        let new_text = format!("{}{}{}", &text[..ac.start], ins, after);
        let caret = ac.start + ins.len();
        let units = new_text[..caret].encode_utf16().count() as u32;
        let content = pillify(&new_text, &self.env_value());
        self.url.update(cx, |s, cx| {
            s.set_value(content, window, cx);
            s.set_cursor_position(
                gpui_component::input::Position {
                    line: 0,
                    character: units,
                },
                window,
                cx,
            );
        });
        self.on_edit(cx);
        self.sync_path_rows(window, cx);
        cx.notify();
    }

    pub fn on_edit(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        self.data.save();
        cx.notify();
    }

    /// Write editor contents back into the model.
    pub fn commit(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.loaded_req.clone() else { return };
        if self.active_id().as_deref() != Some(loaded.as_str()) {
            return;
        }
        let url = self.url.read(cx).value().to_string();
        let body = self.body.read(cx).value().to_string();
        let vars = self.gql_vars.read(cx).value().to_string();
        let docs = self.docs.read(cx).value().to_string();
        let pre = self.pre_script.read(cx).value().to_string();
        let post = self.post_script.read(cx).value().to_string();
        let (a, b, c) = (
            self.auth_a.read(cx).value().to_string(),
            self.auth_b.read(cx).value().to_string(),
            self.auth_c.read(cx).value().to_string(),
        );
        let (d, e, f) = (
            self.auth_d.read(cx).value().to_string(),
            self.auth_e.read(cx).value().to_string(),
            self.auth_f.read(cx).value().to_string(),
        );
        let params = self.read_rows(KvKind::Params, cx);
        let headers = self.read_rows(KvKind::Headers, cx);
        let form = self.read_rows(KvKind::Form, cx);
        let path_params: Vec<Pair> = self
            .path_rows
            .iter()
            .map(|(n, e)| Pair::new(n, e.read(cx).value().as_ref()))
            .collect();
        let bulk = self.bulk;
        let proto_path = self.grpc_input.read(cx).value().trim().to_string();
        let Some(ws) = self.ws_mut() else { return };
        let Some(item) = ws.item_mut(&loaded) else { return };
        let Some(r) = item.req_mut() else { return };
        if r.proto == ReqProto::Grpc {
            r.grpc_proto = proto_path;
        }
        r.url = url;
        r.body_text = body;
        r.body_vars = vars;
        r.description = docs;
        r.pre_script = pre;
        r.post_script = post;
        r.path_params = path_params;
        if !bulk {
            // in bulk mode the model is written by the bulk editor handler instead
            r.params = params;
            r.headers = headers;
        }
        r.body_form = form;
        match r.auth.kind {
            AuthKind::None => {}
            AuthKind::Basic | AuthKind::Digest => {
                r.auth.a = a;
                r.auth.b = b;
            }
            AuthKind::Bearer => {
                r.auth.b = b;
                r.auth.c = c;
            }
            AuthKind::ApiKey => {
                r.auth.a = a;
                r.auth.b = b;
            }
            AuthKind::OAuth2 => {
                r.auth.a = a;
                r.auth.b = b;
                r.auth.c = c;
                r.auth.d = d;
                r.auth.e = e;
                r.auth.f = f;
            }
        }
    }

    pub fn mutate_req(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut RequestData)) {
        self.commit(cx);
        if let Some(id) = self.active_id()
            && let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| i.req_mut())
        {
            f(r);
        }
        self.data.save();
        cx.notify();
    }

    // ---- sending ---------------------------------------------------------

    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        match self.active_req().map(|r| r.proto) {
            Some(ReqProto::Ws) => {
                // like Insomnia: connect first, then send the message while connected
                if self.ws_open(&id) {
                    self.ws_send(cx);
                } else if !self.ws_live(&id) {
                    self.ws_toggle(window, cx);
                }
                return;
            }
            Some(ReqProto::Grpc) => {
                self.grpc_send(window, cx);
                return;
            }
            _ => {}
        }
        if self.sending.contains(&id) {
            return;
        }
        let Some(mut r) = self.active_req().cloned() else {
            return;
        };
        let plugin_list = plugins::load();
        self.resolve_tags(&mut r, &plugin_list, &self.env_value());
        if r.url.trim().is_empty() {
            self.toast("Enter a URL first", cx);
            return;
        }
        let env = self.env_value();
        let mut prepared = http::prepare(&r, &env);
        let mut pre_log: Vec<(char, String)> = vec![];
        if !plugin_list.is_empty() {
            let out = plugins::request_hooks(
                &plugin_list,
                script::request_json(
                    &prepared.url,
                    &prepared.method,
                    &prepared.headers,
                    &http::body_text(&prepared.body),
                ),
                env.clone(),
            );
            for l in &out.logs {
                pre_log.push(('*', format!("[plugin] {l}")));
            }
            if let Some(e) = &out.error {
                pre_log.push(('!', format!("[plugin] {e}")));
            } else {
                let rq = &out.request;
                prepared.url = rq["url"].as_str().unwrap_or(&prepared.url).to_string();
                prepared.method = rq["method"].as_str().unwrap_or(&prepared.method).to_uppercase();
                prepared.headers = rq["headers"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|h| {
                                (
                                    h[0].as_str().unwrap_or("").to_string(),
                                    h[1].as_str().unwrap_or("").to_string(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(b) = rq["body"].as_str()
                    && b != http::body_text(&prepared.body)
                {
                    prepared.body = http::PreparedBody::Raw(b.to_string());
                }
                self.apply_env_diff(&env, &out.env);
            }
        }
        if !r.pre_script.trim().is_empty() {
            let input = serde_json::json!({ "request": script::request_json(&prepared.url, &prepared.method, &prepared.headers, &http::body_text(&prepared.body)), "environment": env });
            let out = script::run(&r.pre_script, &input);
            self.apply_env_diff(&env, &out.env);
            script_timeline("pre-request", &out, &mut pre_log);
            if let Some(e) = out.error {
                let res = Response {
                    error: Some(format!("Pre-request script error: {e}")),
                    url: prepared.url.clone(),
                    at: now_secs(),
                    timeline: pre_log,
                    ..Default::default()
                };
                self.on_response(id, res, window, cx);
                return;
            }
            let rq = &out.request;
            prepared.url = rq["url"].as_str().unwrap_or(&prepared.url).to_string();
            prepared.method = rq["method"].as_str().unwrap_or(&prepared.method).to_uppercase();
            prepared.headers = rq["headers"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|h| {
                            (
                                h[0].as_str().unwrap_or("").to_string(),
                                h[1].as_str().unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            if let Some(b) = rq["body"].as_str()
                && b != http::body_text(&prepared.body)
            {
                prepared.body = http::PreparedBody::Raw(b.to_string());
            }
        }
        let env_after_pre = self.env_value();
        let post_code = r.post_script.clone();
        let req_snapshot = script::request_json(
            &prepared.url,
            &prepared.method,
            &prepared.headers,
            &http::body_text(&prepared.body),
        );
        let settings = self.data.settings.clone();
        let jar = self.data.cookies.clone();
        let follow = r.follow_redirects;
        let tls = {
            let host = http::host_of(&prepared.url);
            let w = self.ws();
            http::Tls {
                ca: w.map(|w| w.ca_cert.clone()).unwrap_or_default(),
                client: w.and_then(|w| {
                    w.client_certs
                        .iter()
                        .find(|c| {
                            c.enabled && !c.cert.is_empty() && !c.key.is_empty() && http::host_matches(&c.host, &host)
                        })
                        .map(|c| (c.cert.clone(), c.key.clone()))
                }),
            }
        };
        self.sending.insert(id.clone());
        let generation = self.send_gen.entry(id.clone()).or_insert(0);
        *generation += 1;
        let generation = *generation;
        self.resp_tab = RespTab::Preview;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let (mut res, post) = cx
                .background_executor()
                .spawn(async move {
                    let res = http::send(prepared, &settings, jar, follow, tls);
                    let mut res = res;
                    if !plugin_list.is_empty() && res.error.is_none() {
                        let resp = serde_json::json!({ "code": res.status, "status": res.status_text, "time": res.elapsed_ms as u64, "size": res.size, "headers": res.headers.iter().map(|(k, v)| serde_json::json!([k, v])).collect::<Vec<_>>(), "body": res.text() });
                        let o = plugins::response_hooks(&plugin_list, req_snapshot.clone(), resp, env_after_pre.clone());
                        for l in o.logs {
                            res.timeline.push(('*', format!("[plugin] {l}")));
                        }
                        if let Some(e) = o.error {
                            res.timeline.push(('!', format!("[plugin] {e}")));
                        }
                    }
                    let post = if post_code.trim().is_empty() || res.error.is_some() {
                        None
                    } else {
                        let input = serde_json::json!({
                            "request": req_snapshot,
                            "environment": env_after_pre,
                            "response": { "code": res.status, "status": res.status_text, "time": res.elapsed_ms as u64, "size": res.size, "headers": res.headers.iter().map(|(k, v)| serde_json::json!([k, v])).collect::<Vec<_>>(), "body": res.text() },
                        });
                        Some((script::run(&post_code, &input), env_after_pre))
                    };
                    (res, post)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // A cancelled (or superseded) request must not overwrite state.
                if this.send_gen.get(&id) == Some(&generation) {
                    let mut tl = pre_log;
                    tl.append(&mut res.timeline);
                    res.timeline = tl;
                    if let Some((out, before)) = post {
                        this.apply_env_diff(&before, &out.env);
                        script_timeline("after-response", &out, &mut res.timeline);
                        let failed = out.tests.iter().filter(|t| !t.1).count();
                        if !out.tests.is_empty() {
                            this.toast(format!("Tests: {} passed, {} failed", out.tests.len() - failed, failed), cx);
                        }
                        if let Some(e) = out.error {
                            this.toast(format!("After-response script error: {e}"), cx);
                        }
                    }
                    this.on_response(id, res, window, cx)
                }
            });
        })
        .detach();
    }

    /// Persist `environment.set/unset` calls from a script into the active (or base) environment.
    fn apply_env_diff(&mut self, before: &serde_json::Value, after: &serde_json::Value) {
        let (Some(b), Some(a)) = (before.as_object(), after.as_object()) else {
            return;
        };
        let changed: Vec<(String, serde_json::Value)> = a
            .iter()
            .filter(|(k, v)| b.get(*k) != Some(*v))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let removed: Vec<String> = b.keys().filter(|k| !a.contains_key(*k)).cloned().collect();
        if changed.is_empty() && removed.is_empty() {
            return;
        }
        let Some(w) = self.ws_mut() else { return };
        let sub = w
            .active_env
            .clone()
            .and_then(|id| w.environments.iter().position(|e| e.id == id));
        let text = match sub {
            Some(i) => w.environments[i].data.clone(),
            None => w.base_env.clone(),
        };
        let mut obj = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        for (k, v) in changed {
            obj.insert(k, v);
        }
        for k in removed {
            obj.remove(&k);
        }
        let out = serde_json::to_string_pretty(&serde_json::Value::Object(obj)).unwrap_or(text);
        match sub {
            Some(i) => w.environments[i].data = out,
            None => w.base_env = out,
        }
        self.data.save();
    }

    /// Expand `{% response ... %}` chaining tags using the latest stored responses.
    fn resolve_tags(&self, r: &mut RequestData, plugins: &[(String, String)], env: &serde_json::Value) {
        let look = |id: &str| {
            self.responses
                .get(id)
                .cloned()
                .or_else(|| self.history.get(id).and_then(|h| h.first().cloned()))
        };
        let f = |s: &mut String| {
            if s.contains("{%") {
                *s = http::resolve_response_tags(s, &look);
                if !plugins.is_empty() {
                    *s = plugins::expand_tags(s, plugins, env);
                }
            }
        };
        f(&mut r.url);
        f(&mut r.body_text);
        f(&mut r.body_vars);
        for p in r
            .params
            .iter_mut()
            .chain(r.headers.iter_mut())
            .chain(r.body_form.iter_mut())
            .chain(r.path_params.iter_mut())
        {
            f(&mut p.name);
            f(&mut p.value);
        }
        for a in [
            &mut r.auth.a,
            &mut r.auth.b,
            &mut r.auth.c,
            &mut r.auth.d,
            &mut r.auth.e,
            &mut r.auth.f,
        ] {
            f(a);
        }
    }

    pub fn cancel_send(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active_id()
            && self.sending.remove(&id)
        {
            *self.send_gen.entry(id).or_insert(0) += 1;
            self.toast("Request cancelled", cx);
        }
        cx.notify();
    }

    pub fn send_after(&mut self, secs: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.toast(format!("Sending in {secs}s…"), cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(secs))
                .await;
            let _ = this.update_in(cx, |this, w, cx| this.send(w, cx));
        })
        .detach();
    }

    pub fn start_repeat(&mut self, secs: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.repeat_gen += 1;
        let g = self.repeat_gen;
        self.repeat_secs = Some(secs);
        self.toast(format!("Repeating every {secs}s — stop it from the Send menu"), cx);
        self.send(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(secs))
                    .await;
                let go = this.update_in(cx, |this, w, cx| {
                    if this.repeat_gen != g {
                        return false;
                    }
                    this.send(w, cx);
                    true
                });
                if !matches!(go, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_response(&mut self, id: String, res: Response, window: &mut Window, cx: &mut Context<Self>) {
        self.sending.remove(&id);
        if self.data.settings.store_cookies {
            for c in &res.cookies {
                if let Some(e) = self
                    .data
                    .cookies
                    .iter_mut()
                    .find(|e| e.domain == c.domain && e.path == c.path && e.name == c.name)
                {
                    e.value = c.value.clone();
                } else {
                    self.data.cookies.push(c.clone());
                }
            }
            self.data.save();
        }
        let h = self.history.entry(id.clone()).or_default();
        h.insert(0, res.clone());
        h.truncate(20);
        self.responses.insert(id.clone(), res);
        if self.active_id().as_deref() == Some(id.as_str()) {
            self.show_response(window, cx);
        }
        cx.notify();
    }

    /// Fill the response viewer for the active request.
    pub fn show_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_req().map(|r| r.proto) == Some(ReqProto::Grpc) {
            let text = self
                .active_id()
                .and_then(|id| self.grpc_results.get(&id).map(|r| r.1.clone()))
                .unwrap_or_default();
            self.resp_view.update(cx, |s, cx| {
                s.set_highlighter("json", cx);
                s.set_value(text, window, cx);
            });
            return;
        }
        let (text, lang) = match self.active_id().and_then(|id| self.responses.get(&id)) {
            Some(r) => {
                let filter = self.resp_filter.read(cx).value().to_string();
                let t = if let Some(e) = &r.error {
                    format!("Error: {e}")
                } else if self.resp_raw {
                    r.text()
                } else if !filter.trim().is_empty() {
                    http::json_filter(&r.text(), &filter).unwrap_or_else(|e| e)
                } else {
                    r.pretty()
                };
                let t = if t.len() > 3_000_000 {
                    format!(
                        "{}\n\n… truncated ({} total)",
                        &t[..t
                            .char_indices()
                            .take_while(|(i, _)| *i < 3_000_000)
                            .last()
                            .map(|(i, _)| i)
                            .unwrap_or(0)],
                        crate::ui::format_size(r.size)
                    )
                } else {
                    t
                };
                (t, if self.resp_raw { "plaintext" } else { r.language() })
            }
            None => (String::new(), "plaintext"),
        };
        self.resp_view.update(cx, |s, cx| {
            s.set_highlighter(lang, cx);
            s.set_value(text, window, cx);
        });
    }

    // ---- request tree ops ------------------------------------------------

    pub fn create_request(
        &mut self,
        name: &str,
        parent: Option<String>,
        proto: ReqProto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = new_id("req");
        let rd = RequestData {
            proto,
            method: match proto {
                ReqProto::Http => "GET",
                ReqProto::Ws => "WS",
                ReqProto::Grpc => "GRPC",
            }
            .into(),
            ..Default::default()
        };
        let item = Item {
            id: id.clone(),
            parent: parent.clone(),
            name: name.into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(rd)),
        };
        if let Some(w) = self.ws_mut() {
            w.items.push(item);
            if let Some(p) = parent
                && let Some(pi) = w.item_mut(&p)
            {
                pi.expanded = true;
            }
        }
        self.loaded_req = None;
        self.commit_noop();
        self.select_request_force(&id, window, cx);
    }

    fn commit_noop(&mut self) {}

    pub fn select_request_force(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(w) = self.ws_mut() {
            w.active_request = Some(id.to_string());
        }
        if !self.tabs.iter().any(|t| t == id) {
            self.tabs.push(id.to_string());
        }
        self.load_request(window, cx);
        self.data.save();
        cx.notify();
    }

    pub fn create_folder(&mut self, name: &str, parent: Option<String>, cx: &mut Context<Self>) {
        if let Some(w) = self.ws_mut() {
            w.items.push(Item {
                id: new_id("fld"),
                parent,
                name: name.into(),
                expanded: true,
                kind: ItemKind::Folder,
            });
        }
        self.data.save();
        cx.notify();
    }

    pub fn delete_item(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let was_active = self.active_id();
        let removed_active = was_active
            .as_ref()
            .map(|a| self.ws().map(|w| w.is_descendant(a, id)).unwrap_or(false))
            .unwrap_or(false);
        if let Some(w) = self.ws_mut() {
            w.remove_item(id);
        }
        let alive: Vec<String> = self
            .ws()
            .map(|w| w.items.iter().map(|i| i.id.clone()).collect())
            .unwrap_or_default();
        self.tabs.retain(|t| alive.contains(t));
        self.ws_conns.retain(|k, _| alive.contains(k));
        self.grpc_results.retain(|k, _| alive.contains(k));
        if removed_active {
            if let Some(w) = self.ws_mut() {
                w.active_request = None;
            }
            self.clear_editors(window, cx);
        }
        self.data.save();
        cx.notify();
    }

    pub fn duplicate_item(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let new = self.ws_mut().and_then(|w| w.duplicate_item(id, None));
        if let Some(n) = new {
            let is_req = self
                .ws()
                .and_then(|w| w.item(&n))
                .map(|i| !i.is_folder())
                .unwrap_or(false);
            if is_req {
                self.loaded_req = None;
                self.select_request_force(&n, window, cx);
            }
        }
        self.data.save();
        cx.notify();
    }

    pub fn move_item(&mut self, id: &str, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        if id == target {
            return;
        }
        self.commit(cx);
        let Some(w) = self.ws_mut() else { return };
        let Some(t) = w.item(target).cloned() else { return };
        if t.is_folder() {
            w.move_item(id, Some(t.id.clone()), None);
            if let Some(f) = w.item_mut(&t.id) {
                f.expanded = true;
            }
        } else {
            w.move_item(id, t.parent.clone(), Some(target));
        }
        let _ = window;
        self.data.save();
        cx.notify();
    }

    pub fn move_item_to_root(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit(cx);
        if let Some(w) = self.ws_mut() {
            w.move_item(id, None, None);
        }
        self.data.save();
        cx.notify();
    }

    /// Debug helper for offscreen screenshots: apply a named scene.
    #[cfg(feature = "screenshots")]
    pub fn debug_scene(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            name,
            "plugin-demo" | "plugin-reset" | "script-demo" | "script-clear" | "image"
        ) && self.ws().is_none()
            && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
        {
            self.open_workspace(&wid, window, cx);
        }
        let reqs: Vec<String> = self
            .ws()
            .map(|w| {
                w.items
                    .iter()
                    .filter(|i| i.req().is_some())
                    .map(|i| i.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        match name {
            "dashboard" => self.go_dashboard(cx),
            "get" | "post" => {
                if self.ws().is_none() {
                    let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone()) else {
                        return;
                    };
                    self.open_workspace(&wid, window, cx);
                }
                self.modal = None;
                self.menu = None;
                let ix = if name == "post" { 1 } else { 0 };
                if let Some(rid) = reqs.get(ix).cloned() {
                    self.select_request(&rid, window, cx);
                    self.send(window, cx);
                }
            }
            "plugin-demo" => {
                if let Some(id) = reqs.first().cloned() {
                    if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| {
                        if let ItemKind::Request(r) = &mut i.kind {
                            Some(r)
                        } else {
                            None
                        }
                    }) {
                        r.url = "{{ _.base_url }}/get?x={% shout 'hi' %}".into();
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                    self.resp_tab = RespTab::Timeline;
                    self.send(window, cx);
                }
            }
            "plugin-reset" => {
                if let Some(id) = reqs.first().cloned() {
                    if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| {
                        if let ItemKind::Request(r) = &mut i.kind {
                            Some(r)
                        } else {
                            None
                        }
                    }) {
                        r.url = "{{ _.base_url }}/get".into();
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                }
            }
            "image" => {
                if let Some(id) = reqs.first().cloned() {
                    if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| {
                        if let ItemKind::Request(r) = &mut i.kind {
                            Some(r)
                        } else {
                            None
                        }
                    }) {
                        r.url = "https://httpbin.org/image/png".into();
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                    self.send(window, cx);
                }
            }
            "script-demo" | "script-clear" => {
                if let Some(id) = reqs.first().cloned() {
                    let demo = name == "script-demo";
                    if let Some(ItemKind::Request(r)) = self.ws_mut().and_then(|w| w.item_mut(&id)).map(|i| &mut i.kind)
                    {
                        r.pre_script = if demo {
                            "insomnia.request.headers.add({key: 'X-From-Script', value: 'yes'});\ninsomnia.environment.set('seen', 1);\nconsole.log('about to send', insomnia.request.url);".into()
                        } else {
                            String::new()
                        };
                        r.post_script = if demo {
                            "insomnia.test('status is 200', () => insomnia.expect(insomnia.response.code).to.equal(200));\ninsomnia.test('script header echoed', () => insomnia.expect(insomnia.response.json().headers['X-From-Script']).to.equal('yes'));\ninsomnia.test('deliberate failure', () => insomnia.expect(1).to.equal(2));".into()
                        } else {
                            String::new()
                        };
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                    if demo {
                        self.req_tab = ReqTab::Scripts;
                        self.resp_tab = RespTab::Timeline;
                        self.send(window, cx);
                    }
                }
            }
            "params" => self.req_tab = ReqTab::Query,
            "headers" => self.req_tab = ReqTab::Headers,
            "auth" => self.req_tab = ReqTab::Auth,
            "body" => self.req_tab = ReqTab::Body,
            "scripts" => self.req_tab = ReqTab::Scripts,
            "docs" => self.req_tab = ReqTab::Docs,
            "r-headers" => self.resp_tab = RespTab::Headers,
            "r-cookies" => self.resp_tab = RespTab::Cookies,
            "r-console" => self.resp_tab = RespTab::Timeline,
            "r-preview" => self.resp_tab = RespTab::Preview,
            "prefs" => self.open_settings(window, cx),
            "env" => self.open_env_modal(window, cx),
            "cookies" => self.modal = Some(Modal::Cookies),
            "certs" => self.open_certs(window, cx),
            "mock" => self.open_mock(window, cx),
            "runner" => {
                self.modal = Some(Modal::Runner);
                self.run_all(window, cx);
            }
            "git" => self.open_git(window, cx),
            n if n.starts_with("new-ws:") => {
                if self.ws().is_none()
                    && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
                {
                    self.open_workspace(&wid, window, cx);
                }
                self.create_request("Demo WebSocket", None, ReqProto::Ws, window, cx);
                let url = n["new-ws:".len()..].to_string();
                self.url.update(cx, |s, cx| s.set_value(url, window, cx));
                self.body.update(cx, |s, cx| {
                    s.set_value("hello from insomnia-rs".to_string(), window, cx)
                });
                self.commit(cx);
            }
            n if n.starts_with("new-grpc:") => {
                if self.ws().is_none()
                    && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
                {
                    self.open_workspace(&wid, window, cx);
                }
                self.create_request("Demo gRPC", None, ReqProto::Grpc, window, cx);
                let spec = n["new-grpc:".len()..].to_string();
                let (addr, proto) = spec.split_once('|').unwrap_or((spec.as_str(), ""));
                self.url.update(cx, |s, cx| s.set_value(addr.to_string(), window, cx));
                self.grpc_input
                    .update(cx, |s, cx| s.set_value(proto.to_string(), window, cx));
                self.grpc_load(window, cx);
            }
            n if n.starts_with("url:") => {
                // type into the URL field of the first request (screenshot demo); `|` marks the caret
                if self.ws().is_none()
                    && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
                {
                    self.open_workspace(&wid, window, cx);
                }
                if let Some(id) = reqs.first().cloned() {
                    self.select_request_force(&id, window, cx);
                }
                let spec = n["url:".len()..].to_string();
                let caret = spec.find('|');
                let text = spec.replace('|', "");
                let units = text[..caret.unwrap_or(text.len())].encode_utf16().count() as u32;
                let content = pillify(&text, &self.env_value());
                self.url.update(cx, |s, cx| {
                    s.set_value(content, window, cx);
                    s.set_cursor_position(
                        gpui_component::input::Position {
                            line: 0,
                            character: units,
                        },
                        window,
                        cx,
                    );
                });
                self.update_autocomplete(cx);
            }
            "tab-proto" => self.req_tab = ReqTab::Proto,
            "tab-message" => self.req_tab = ReqTab::Body,
            "grpc-send" => self.grpc_send(window, cx),
            "ws-connect" => self.ws_toggle(window, cx),
            "ws-send" => self.ws_send(cx),
            "ws-close" => {
                if let Some(id) = self.active_id()
                    && self.ws_live(&id)
                {
                    self.ws_toggle(window, cx);
                }
            }
            n if n.starts_with("git-commit:") => {
                self.open_git(window, cx);
                let dir = n["git-commit:".len()..].to_string();
                self.git_inputs[0].update(cx, |s, cx| s.set_value(dir, window, cx));
                self.git_inputs[1].update(cx, |s, cx| {
                    s.set_value("Snapshot from insomnia-rs".to_string(), window, cx)
                });
                self.git_run("commit", window, cx);
            }
            "import" => self.modal = Some(Modal::Import),
            "about" => self.modal = Some(Modal::About),
            "code" => {
                if let Some(id) = self.active_id() {
                    self.generate_code(&id, window, cx);
                }
            }
            "menu-send" => {
                let items = vec![
                    MenuItemDef::new("Send Now", MenuAction::SendNow),
                    MenuItemDef::new("Generate Client Code", MenuAction::GenerateCode).sep(),
                    MenuItemDef::new("Copy as cURL", MenuAction::CopyCurl),
                ];
                self.open_menu(point(px(540.), px(110.)), items, 200.0, cx);
            }
            "menu-item" => {
                if let Some(id) = self.active_id() {
                    let items = crate::views::item_menu(&id, false, true);
                    self.open_menu(point(px(120.), px(180.)), items, 220.0, cx);
                }
            }
            n if n.starts_with("theme:") => self.set_theme(&n[6..], window, cx),
            "light" => self.set_dark(false, window, cx),
            "dark" => self.set_dark(true, window, cx),
            "close" => {
                self.modal = None;
                self.menu = None;
            }
            _ => {}
        }
        cx.notify();
    }

    /// Run every request in the collection in order, collecting status and script test results.
    pub fn run_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.runner_running {
            return;
        }
        self.commit(cx);
        let Some(w) = self.ws() else { return };
        let jobs: Vec<(String, String, String)> = w
            .items
            .iter()
            .filter_map(|i| {
                i.req()
                    .filter(|r| r.proto == ReqProto::Http)
                    .map(|r| (i.id.clone(), i.name.clone(), r.method.clone()))
            })
            .collect();
        self.runner.clear();
        self.runner_running = true;
        self.runner_gen += 1;
        let g = self.runner_gen;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            for (id, name, method) in jobs {
                let started = this.update_in(cx, |this, w, cx| {
                    if this.runner_gen != g {
                        return false;
                    }
                    this.select_request_force(&id, w, cx);
                    this.send(w, cx);
                    if !this.sending.contains(&id) {
                        this.runner.push(RunRow {
                            name: name.clone(),
                            method: method.clone(),
                            status: 0,
                            ms: 0,
                            pass: 0,
                            fail: 0,
                            error: Some("skipped (no URL)".into()),
                        });
                    }
                    cx.notify();
                    true
                });
                if !matches!(started, Ok(true)) {
                    break;
                }
                for _ in 0..1200 {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    if matches!(this.update(cx, |this, _| !this.sending.contains(&id)), Ok(true)) {
                        break;
                    }
                }
                let _ = this.update(cx, |this, cx| {
                    if this
                        .runner
                        .last()
                        .map(|r| r.name == name && r.error.as_deref() == Some("skipped (no URL)"))
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let row = match this.responses.get(&id) {
                        Some(r) => RunRow {
                            name: name.clone(),
                            method: method.clone(),
                            status: r.status,
                            ms: r.elapsed_ms,
                            pass: r
                                .timeline
                                .iter()
                                .filter(|(c, l)| *c == '+' && l.starts_with('✓'))
                                .count(),
                            fail: r
                                .timeline
                                .iter()
                                .filter(|(c, l)| *c == '!' && l.starts_with('✗'))
                                .count(),
                            error: r.error.clone(),
                        },
                        None => RunRow {
                            name: name.clone(),
                            method: method.clone(),
                            status: 0,
                            ms: 0,
                            pass: 0,
                            fail: 0,
                            error: Some("no response".into()),
                        },
                    };
                    this.runner.push(row);
                    cx.notify();
                });
            }
            let _ = this.update(cx, |this, cx| {
                this.runner_running = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// `git` helpers for collection sync. Files are written as `<repo>/<collection>.insomnia.json`.
    pub fn git_run(&mut self, op: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self.git_inputs[0].read(cx).value().trim().to_string();
        let msg = self.git_inputs[1].read(cx).value().trim().to_string();
        let Some(w) = self.ws().cloned() else { return };
        if dir.is_empty() {
            self.git_log = "Enter the path of a local git repository first.".into();
            cx.notify();
            return;
        }
        self.data.settings.git_dir = dir.clone();
        self.data.save();
        let file = format!("{}.insomnia.json", w.name.replace(['/', '\\'], "_"));
        let exported = io::export_workspace(&w);
        self.git_log = format!("Running {op}…");
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let out = cx
                .background_executor()
                .spawn(async move {
                    let git = |args: &[&str]| -> String {
                        match std::process::Command::new("git").args(args).current_dir(&dir).output() {
                            Ok(o) => format!(
                                "$ git {}\n{}{}",
                                args.join(" "),
                                String::from_utf8_lossy(&o.stdout),
                                String::from_utf8_lossy(&o.stderr)
                            ),
                            Err(e) => format!("$ git {}\n{e}\n", args.join(" ")),
                        }
                    };
                    let mut log = String::new();
                    let path = std::path::Path::new(&dir).join(&file);
                    match op {
                        "commit" => {
                            if let Err(e) = std::fs::write(&path, &exported) {
                                return (format!("Could not write {}: {e}", path.display()), None);
                            }
                            log += &git(&["add", &file]);
                            let m = if msg.is_empty() {
                                "Update collection"
                            } else {
                                msg.as_str()
                            };
                            log += &git(&["commit", "-m", m]);
                            (log, None)
                        }
                        "pull" => {
                            log += &git(&["pull", "--ff-only"]);
                            match std::fs::read_to_string(&path) {
                                Ok(t) => (log, Some(t)),
                                Err(e) => (format!("{log}\nNo {file} in the repository: {e}"), None),
                            }
                        }
                        "push" => (git(&["push"]), None),
                        _ => (git(&["status", "--short", "--branch"]), None),
                    }
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.git_log = out.0;
                if let Some(text) = out.1 {
                    // replace the open collection with the pulled version (same id so tabs stay valid)
                    match io::import_any(&text) {
                        Ok(mut ws) if !ws.is_empty() => {
                            let mut nw = ws.remove(0);
                            if let Some(cur) = this.cur_ws.clone() {
                                nw.id = cur.clone();
                                if let Some(slot) = this.data.workspaces.iter_mut().find(|w| w.id == cur) {
                                    *slot = nw;
                                }
                            }
                            this.loaded_req = None;
                            this.data.save();
                            this.git_log += "\nCollection updated from the repository.";
                            this.load_request(window, cx);
                        }
                        _ => this.git_log += "\nThe pulled file is not a valid collection.",
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ---- WebSocket requests ------------------------------------------------

    pub fn ws_live(&self, id: &str) -> bool {
        self.ws_conns
            .get(id)
            .map(|c| !c.done.load(std::sync::atomic::Ordering::SeqCst))
            .unwrap_or(false)
    }

    pub fn ws_open(&self, id: &str) -> bool {
        self.ws_conns
            .get(id)
            .map(|c| c.open.load(std::sync::atomic::Ordering::SeqCst))
            .unwrap_or(false)
    }

    /// Connect the active WebSocket request, or disconnect it when already live.
    pub fn ws_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        if self.ws_live(&id) {
            self.ws_conns.remove(&id);
            cx.notify();
            return;
        }
        self.ws_conns.remove(&id);
        let Some(r) = self.active_req().cloned() else { return };
        if r.url.trim().is_empty() {
            self.toast("Enter a ws:// or wss:// URL", cx);
            return;
        }
        let env = self.env_value();
        let url = interpolate(r.url.trim(), &env);
        let headers: Vec<(String, String)> = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.name.is_empty())
            .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
            .collect();
        self.ws_conns
            .insert(id.clone(), crate::ws::WsConn::connect(url, headers));
        // repaint while the connection is alive
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(150)).await;
                let alive = this.update_in(cx, |this, _w, cx| {
                    cx.notify();
                    this.ws_live(&id)
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// Send the message editor's text over the active WebSocket.
    pub fn ws_send(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        let Some(m) = self.active_req().map(|r| r.body_text.clone()) else {
            return;
        };
        if m.is_empty() {
            self.toast("Type a message first", cx);
            return;
        }
        if self.ws_open(&id) {
            let m = interpolate(&m, &self.env_value());
            if let Some(c) = self.ws_conns.get(&id) {
                c.send(m);
            }
            cx.notify();
        } else {
            self.toast("Not connected", cx);
        }
    }

    // ---- gRPC requests -----------------------------------------------------

    /// Compile (and cache) a `.proto` file.
    pub fn grpc_ensure(&mut self, path: &str) {
        if path.is_empty() || self.grpc_cache.contains_key(path) {
            return;
        }
        self.grpc_cache.insert(path.to_string(), crate::grpc::load_proto(path));
    }

    /// Methods of the active request's proto file.
    pub fn grpc_methods(&self) -> Vec<crate::grpc::MethodInfo> {
        let path = self.active_req().map(|r| r.grpc_proto.clone()).unwrap_or_default();
        match self.grpc_cache.get(&path) {
            Some(Ok((_, m))) => m.clone(),
            _ => vec![],
        }
    }

    pub fn grpc_note(&self) -> Option<(String, bool)> {
        let path = self.active_req().map(|r| r.grpc_proto.clone()).unwrap_or_default();
        match self.grpc_cache.get(&path) {
            Some(Err(e)) => Some((format!("Could not load proto: {e}"), true)),
            Some(Ok((_, m))) => Some((format!("Loaded {} methods", m.len()), false)),
            None => None,
        }
    }

    /// (Re)compile the proto file typed into the Proto tab and pick its first method when none is selected.
    pub fn grpc_load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.grpc_input.read(cx).value().trim().to_string();
        self.grpc_cache.remove(&path);
        self.commit(cx);
        self.grpc_ensure(&path);
        let methods = self.grpc_methods();
        let current = self.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default();
        if !methods.is_empty() && !methods.iter().any(|m| m.path == current) {
            self.grpc_select(0, window, cx);
        }
        self.data.save();
        cx.notify();
    }

    pub fn grpc_select(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let methods = self.grpc_methods();
        let Some(m) = methods.get(i).cloned() else { return };
        self.commit(cx);
        let Some(r) = self.active_req().cloned() else { return };
        let Some(Ok((pool, _))) = self.grpc_cache.get(&r.grpc_proto) else {
            return;
        };
        let old_tpl = if r.grpc_method.is_empty() {
            String::new()
        } else {
            crate::grpc::request_template(pool, &r.grpc_method)
        };
        let tpl = crate::grpc::request_template(pool, &m.path);
        let replace = r.body_text.trim().is_empty() || r.body_text == old_tpl;
        self.mutate_req(cx, |r| {
            r.grpc_method = m.path.clone();
            if replace {
                r.body_text = tpl.clone();
            }
        });
        if replace {
            self.body.update(cx, |s, cx| s.set_value(tpl, window, cx));
        }
        cx.notify();
    }

    pub fn grpc_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        let Some(r) = self.active_req().cloned() else { return };
        if self.grpc_busy.contains(&id) {
            return;
        }
        self.grpc_ensure(&r.grpc_proto);
        let (pool, methods) = match self.grpc_cache.get(&r.grpc_proto) {
            Some(Ok((p, m))) => (p.clone(), m.clone()),
            _ => {
                self.grpc_results.insert(
                    id,
                    ("Load a .proto file first (Proto tab).".into(), String::new(), true),
                );
                self.show_response(window, cx);
                cx.notify();
                return;
            }
        };
        let Some(m) = methods.iter().find(|m| m.path == r.grpc_method).cloned() else {
            self.grpc_results
                .insert(id, ("Pick a method first (Proto tab).".into(), String::new(), true));
            self.show_response(window, cx);
            cx.notify();
            return;
        };
        if r.url.trim().is_empty() {
            self.toast("Enter the server address first", cx);
            return;
        }
        let env = self.env_value();
        let json = interpolate(&r.body_text, &env);
        let addr = interpolate(r.url.trim(), &env);
        let meta: Vec<(String, String)> = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.name.is_empty())
            .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
            .collect();
        self.grpc_busy.insert(id.clone());
        self.grpc_results
            .insert(id.clone(), (format!("Calling {}…", m.label), String::new(), false));
        self.show_response(window, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::grpc::call(pool, m.path, addr, json, meta) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.grpc_busy.remove(&id);
                let out = match res {
                    Ok(r) => (
                        format!(
                            "{}{} · {} ms",
                            r.status,
                            if r.detail.is_empty() {
                                String::new()
                            } else {
                                format!(" — {}", r.detail)
                            },
                            r.elapsed_ms
                        ),
                        r.messages.join("\n\n"),
                        r.status != "Ok",
                    ),
                    Err(e) => ("Error".to_string(), e, true),
                };
                this.grpc_results.insert(id, out);
                this.show_response(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = self.data.settings.git_dir.clone();
        self.git_inputs[0].update(cx, |s, cx| s.set_value(d, window, cx));
        self.modal = Some(Modal::Git);
        cx.notify();
    }

    pub fn open_mock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mock_inputs[0].update(cx, |s, cx| s.set_value("GET".to_string(), window, cx));
        self.mock_inputs[1].update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.mock_inputs[2].update(cx, |s, cx| s.set_value("200".to_string(), window, cx));
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter("json", cx);
            s.set_value("{\n  \"hello\": \"world\"\n}".to_string(), window, cx)
        });
        self.modal = Some(Modal::Mock);
        cx.notify();
    }

    /// Push the current collection's routes into the running mock server.
    fn sync_mock(&mut self) {
        let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
        if let Some(m) = &self.mock {
            *m.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = routes;
        }
    }

    pub fn open_certs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ca = self.ws().map(|w| w.ca_cert.clone()).unwrap_or_default();
        self.cert_inputs[0].update(cx, |s, cx| s.set_value(ca, window, cx));
        for input in &self.cert_inputs[1..4] {
            input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        self.modal = Some(Modal::Certs);
        cx.notify();
    }

    pub fn pick_file(&mut self, which: usize, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.first()
            {
                let v = p.display().to_string();
                let _ = this.update_in(cx, |this, w, cx| {
                    this.cert_inputs[which].update(cx, |s, cx| s.set_value(v, w, cx));
                    if which == 0 {
                        this.save_ca(cx);
                    }
                });
            }
        })
        .detach();
    }

    pub fn save_ca(&mut self, cx: &mut Context<Self>) {
        let v = self.cert_inputs[0].read(cx).value().trim().to_string();
        if let Some(w) = self.ws_mut() {
            w.ca_cert = v;
        }
        self.data.save();
    }

    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (px_, np) = (self.data.settings.proxy.clone(), self.data.settings.no_proxy.clone());
        self.proxy_input.update(cx, |s, cx| s.set_value(px_, window, cx));
        self.noproxy_input.update(cx, |s, cx| s.set_value(np, window, cx));
        self.modal = Some(Modal::Settings);
        cx.notify();
    }

    pub fn generate_code(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        self.modal = Some(Modal::Code(id.to_string()));
        self.render_code(window, cx);
    }

    pub fn render_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Code(id)) = self.modal.clone() else {
            return;
        };
        let env = self.env_value();
        let Some(r) = self.ws().and_then(|w| w.item(&id)).and_then(|i| i.req()).cloned() else {
            return;
        };
        let out = crate::codegen::generate(self.code_lang, &http::prepare(&r, &env));
        let hl = match self.code_lang {
            1 => "python",
            2 | 3 => "javascript",
            4 => "go",
            5 => "php",
            6 => "ruby",
            _ => "shell",
        };
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter(hl, cx);
            s.set_value(out, window, cx)
        });
        cx.notify();
    }

    pub fn copy_curl(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit(cx);
        let env = self.env_value();
        let Some(r) = self.ws().and_then(|w| w.item(id)).and_then(|i| i.req()).cloned() else {
            return;
        };
        let curl = http::to_curl(&http::prepare(&r, &env));
        cx.write_to_clipboard(ClipboardItem::new_string(curl));
        self.toast("Copied as cURL", cx);
    }

    // ---- workspaces ------------------------------------------------------

    pub fn create_workspace(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let w = Workspace::new(name);
        let id = w.id.clone();
        self.data.workspaces.insert(0, w);
        self.data.save();
        self.open_workspace(&id, window, cx);
    }

    pub fn import_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match io::import_any(text) {
            Ok(ws) => {
                let n = ws.len();
                let first = ws.first().map(|w| w.id.clone());
                for w in ws.into_iter().rev() {
                    self.data.workspaces.insert(0, w);
                }
                self.data.save();
                self.modal = None;
                self.toast(format!("Imported {n} collection{}", if n == 1 { "" } else { "s" }), cx);
                if n == 1
                    && let Some(f) = first
                {
                    self.open_workspace(&f, window, cx);
                }
            }
            Err(e) => self.toast(format!("Import failed: {e}"), cx),
        }
        cx.notify();
    }

    // ---- menus -----------------------------------------------------------

    pub fn open_menu(&mut self, pos: Point<Pixels>, items: Vec<MenuItemDef>, min_width: f32, cx: &mut Context<Self>) {
        self.menu = Some(MenuState { pos, items, min_width });
        cx.notify();
    }

    pub fn run_action(&mut self, a: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        match a {
            MenuAction::SetMethod(m) => self.mutate_req(cx, |r| r.method = m),
            MenuAction::SetBody(k) => {
                self.mutate_req(cx, |r| r.body_kind = k);
                self.body.update(cx, |s, cx| s.set_highlighter(k.language(), cx));
                self.req_tab = ReqTab::Body;
            }
            MenuAction::SetAuth(k) => {
                self.mutate_req(cx, |r| {
                    r.auth.kind = k;
                    if k == AuthKind::ApiKey && r.auth.c != "query" {
                        r.auth.c = "header".into();
                    }
                    if k == AuthKind::Bearer && (r.auth.c.is_empty() || r.auth.c == "header" || r.auth.c == "query") {
                        r.auth.c = "Bearer".into();
                    }
                });
                if let Some(a) = self.active_req().map(|r| r.auth.clone()) {
                    self.load_auth(&a, window, cx);
                }
                self.req_tab = ReqTab::Auth;
            }
            MenuAction::SetApiKeyIn(v) => self.mutate_req(cx, |r| r.auth.c = v),
            MenuAction::SetOAuthGrant(v) => self.mutate_req(cx, |r| r.auth.g = v),
            MenuAction::SelectEnv(id) => {
                if let Some(w) = self.ws_mut() {
                    w.active_env = id;
                }
                self.data.save();
            }
            MenuAction::EditEnvs => self.open_env_modal(window, cx),
            MenuAction::ItemRename(id) => {
                let name = self
                    .ws()
                    .and_then(|w| w.item(&id))
                    .map(|i| i.name.clone())
                    .unwrap_or_default();
                self.open_name_modal(NameKind::RenameItem(id), &name, window, cx);
            }
            MenuAction::ItemDuplicate(id) => self.duplicate_item(&id, window, cx),
            MenuAction::ItemDelete(id) => {
                let name = self
                    .ws()
                    .and_then(|w| w.item(&id))
                    .map(|i| i.name.clone())
                    .unwrap_or_default();
                self.modal = Some(Modal::Confirm(
                    format!("Delete \"{name}\"? This cannot be undone."),
                    MenuAction::ItemDelete(id),
                ));
            }
            MenuAction::ItemCopyCurl(id) => self.copy_curl(&id, cx),
            MenuAction::ItemGenerateCode(id) => self.generate_code(&id, window, cx),
            MenuAction::GenerateCode => {
                if let Some(id) = self.active_id() {
                    self.generate_code(&id, window, cx);
                }
            }
            MenuAction::SendNow => self.send(window, cx),
            MenuAction::SetPreview(raw) => {
                self.resp_raw = raw;
                self.show_response(window, cx);
            }
            MenuAction::ItemToggle(id) => {
                if let Some(i) = self.ws_mut().and_then(|w| w.item_mut(&id)) {
                    i.expanded = !i.expanded;
                }
                self.data.save();
            }
            MenuAction::NewRequestIn(p, proto) => {
                let default = match proto {
                    ReqProto::Http => "New Request",
                    ReqProto::Ws => "New WebSocket Request",
                    ReqProto::Grpc => "New gRPC Request",
                };
                self.open_name_modal(NameKind::NewRequest(p, proto), default, window, cx)
            }
            MenuAction::NewFolderIn(p) => self.open_name_modal(NameKind::NewFolder(p), "New Folder", window, cx),
            MenuAction::WsRename(id) => {
                let name = self
                    .data
                    .workspaces
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.name.clone())
                    .unwrap_or_default();
                self.open_name_modal(NameKind::RenameWorkspace(id), &name, window, cx);
            }
            MenuAction::WsDuplicate(id) => {
                if let Some(src) = self.data.workspaces.iter().find(|w| w.id == id).cloned() {
                    let text = io::export_workspace(&src);
                    if let Ok(mut ws) = io::import(&text)
                        && let Some(mut w) = ws.pop()
                    {
                        w.name = format!("{} (Copy)", src.name);
                        w.environments = src.environments.clone();
                        w.base_env = src.base_env.clone();
                        self.data.workspaces.insert(0, w);
                        self.data.save();
                    }
                }
            }
            MenuAction::WsExport(id) => {
                if let Some(w) = self.data.workspaces.iter().find(|w| w.id == id) {
                    let text = io::export_workspace(w);
                    self.show_text("Export (Insomnia v4 JSON)", &text, window, cx);
                }
            }
            MenuAction::WsDelete(id) => {
                let name = self
                    .data
                    .workspaces
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.name.clone())
                    .unwrap_or_default();
                self.modal = Some(Modal::Confirm(
                    format!("Delete collection \"{name}\" and all of its requests?"),
                    MenuAction::WsDelete(id),
                ));
            }
            MenuAction::NewWorkspace => self.open_name_modal(NameKind::NewWorkspace, "My Collection", window, cx),
            MenuAction::ImportDialog => {
                self.modal_editor.update(cx, |s, cx| s.set_value("", window, cx));
                self.modal = Some(Modal::Import);
            }
            MenuAction::ImportClipboard => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.import_text(&t, window, cx);
                } else {
                    self.toast("Clipboard is empty", cx);
                }
            }
            MenuAction::PrettifyBody => {
                let t = self.body.read(cx).value().to_string();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                    if let Ok(p) = serde_json::to_string_pretty(&v) {
                        self.body.update(cx, |s, cx| s.set_value(p, window, cx));
                        self.on_edit(cx);
                    }
                } else {
                    self.toast("Body is not valid JSON", cx);
                }
            }
            MenuAction::CopyResponse => {
                if let Some(r) = self.active_id().and_then(|id| self.responses.get(&id)) {
                    let t = r.text();
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    self.toast("Response copied", cx);
                }
            }
            MenuAction::PickFile(i) => self.pick_file(i, window, cx),
            MenuAction::PluginsOpen => {
                let d = plugins::dir();
                let _ = std::fs::create_dir_all(&d);
                #[cfg(target_os = "macos")]
                let opener = "open";
                #[cfg(not(target_os = "macos"))]
                let opener = "xdg-open";
                let _ = std::process::Command::new(opener).arg(&d).spawn();
            }
            MenuAction::PluginsExample => {
                let d = plugins::dir();
                let f = d.join(plugins::EXAMPLE_NAME);
                if f.exists() {
                    self.toast("The example plugin already exists", cx);
                } else if std::fs::create_dir_all(&d)
                    .and_then(|_| std::fs::write(&f, plugins::EXAMPLE))
                    .is_ok()
                {
                    self.toast(format!("Created {}", f.display()), cx);
                } else {
                    self.toast("Could not create the example plugin", cx);
                }
            }
            MenuAction::GrpcLoad => self.grpc_load(window, cx),
            MenuAction::GrpcSelect(i) => self.grpc_select(i, window, cx),
            MenuAction::GrpcPick => {
                let rx = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: None,
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = rx.await
                        && let Some(p) = paths.first()
                    {
                        let v = p.display().to_string();
                        let _ = this.update_in(cx, |this, w, cx| {
                            this.grpc_input.update(cx, |s, cx| s.set_value(v, w, cx));
                            this.grpc_load(w, cx);
                        });
                    }
                })
                .detach();
            }
            MenuAction::GitRun(op) => self.git_run(op, window, cx),
            MenuAction::MockToggle => {
                if self.mock.is_some() {
                    self.mock = None;
                    self.toast("Mock server stopped", cx);
                } else {
                    let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
                    match crate::mock::MockServer::start(self.data.settings.mock_port, routes) {
                        Ok(m) => {
                            let port = m.port;
                            self.mock = Some(m);
                            self.toast(format!("Mock server listening on http://127.0.0.1:{port}"), cx);
                        }
                        Err(e) => self.toast(e, cx),
                    }
                }
            }
            MenuAction::MockPort(d) => {
                if self.mock.is_none() {
                    let p = (self.data.settings.mock_port as i32 + d).clamp(1024, 65535);
                    self.data.settings.mock_port = p as u16;
                    self.data.save();
                }
            }
            MenuAction::AddMockRoute => {
                let method = self.mock_inputs[0].read(cx).value().trim().to_uppercase();
                let path = self.mock_inputs[1].read(cx).value().trim().to_string();
                let status = self.mock_inputs[2]
                    .read(cx)
                    .value()
                    .trim()
                    .parse::<u16>()
                    .unwrap_or(200);
                let body = self.modal_editor.read(cx).value().to_string();
                if path.is_empty() {
                    self.toast("Enter a path, e.g. /users/:id", cx);
                } else {
                    let content_type = if body.trim_start().starts_with(['{', '[']) {
                        "application/json"
                    } else {
                        "text/plain"
                    }
                    .to_string();
                    let route = MockRoute {
                        id: new_id("mock"),
                        method: if method.is_empty() { "GET".into() } else { method },
                        path: if path.starts_with('/') {
                            path
                        } else {
                            format!("/{path}")
                        },
                        status,
                        body,
                        content_type,
                        enabled: true,
                    };
                    if let Some(w) = self.ws_mut() {
                        w.mock_routes.push(route);
                    }
                    self.data.save();
                    self.sync_mock();
                    self.mock_inputs[1].update(cx, |s, cx| s.set_value(String::new(), window, cx));
                }
            }
            MenuAction::DeleteMockRoute(id) => {
                if let Some(w) = self.ws_mut() {
                    w.mock_routes.retain(|r| r.id != id);
                }
                self.data.save();
                self.sync_mock();
            }
            MenuAction::ToggleMockRoute(id) => {
                if let Some(r) = self
                    .ws_mut()
                    .and_then(|w| w.mock_routes.iter_mut().find(|r| r.id == id))
                {
                    r.enabled = !r.enabled;
                }
                self.data.save();
                self.sync_mock();
            }
            MenuAction::AddCert => {
                let host = self.cert_inputs[1].read(cx).value().trim().to_string();
                let cert = self.cert_inputs[2].read(cx).value().trim().to_string();
                let key = self.cert_inputs[3].read(cx).value().trim().to_string();
                if cert.is_empty() || key.is_empty() {
                    self.toast("Choose both a certificate and a key file", cx);
                } else {
                    if let Some(w) = self.ws_mut() {
                        w.client_certs.push(ClientCert {
                            id: new_id("cert"),
                            host,
                            cert,
                            key,
                            enabled: true,
                        });
                    }
                    self.data.save();
                    for input in &self.cert_inputs[1..4] {
                        input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }
                }
            }
            MenuAction::DeleteCert(id) => {
                if let Some(w) = self.ws_mut() {
                    w.client_certs.retain(|c| c.id != id);
                }
                self.data.save();
            }
            MenuAction::ToggleCert(id) => {
                if let Some(c) = self
                    .ws_mut()
                    .and_then(|w| w.client_certs.iter_mut().find(|c| c.id == id))
                {
                    c.enabled = !c.enabled;
                }
                self.data.save();
            }
            MenuAction::ShowHistory(i) => {
                if let Some(id) = self.active_id()
                    && let Some(r) = self.history.get(&id).and_then(|h| h.get(i)).cloned()
                {
                    self.responses.insert(id, r);
                    self.show_response(window, cx);
                }
            }
            MenuAction::SendDelay => self.open_name_modal(NameKind::SendDelay, "5", window, cx),
            MenuAction::SendRepeat => self.open_name_modal(NameKind::SendRepeat, "10", window, cx),
            MenuAction::StopRepeat => {
                self.repeat_gen += 1;
                self.repeat_secs = None;
                self.toast("Stopped repeating", cx);
            }
            MenuAction::SaveResponse => {
                if let Some(r) = self.active_id().and_then(|id| self.responses.get(&id)) {
                    let head = String::from_utf8_lossy(&r.body[..r.body.len().min(64)])
                        .trim_start()
                        .to_string();
                    let ext = if head.starts_with(['{', '[']) {
                        "json"
                    } else if head.starts_with('<') {
                        "html"
                    } else {
                        "txt"
                    };
                    let dir = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
                    let path = dir.join(format!("response-{}.{ext}", r.at));
                    match std::fs::write(&path, &r.body) {
                        Ok(_) => self.toast(format!("Saved to {}", path.display()), cx),
                        Err(e) => self.toast(format!("Save failed: {e}"), cx),
                    }
                }
            }
            MenuAction::CopyCurl => {
                if let Some(id) = self.active_id() {
                    self.copy_curl(&id, cx);
                }
            }
            MenuAction::ClearCookies => {
                self.data.cookies.clear();
                self.data.save();
            }
            MenuAction::DeleteCookie(i) => {
                if i < self.data.cookies.len() {
                    self.data.cookies.remove(i);
                    self.data.save();
                }
            }
            MenuAction::DeleteEnv(id) => {
                if let Some(w) = self.ws_mut() {
                    w.environments.retain(|e| e.id != id);
                    if w.active_env.as_deref() == Some(id.as_str()) {
                        w.active_env = None;
                    }
                }
                self.env_sel = None;
                self.sync_env_editor(window, cx);
                self.data.save();
            }
            MenuAction::CollapseAll | MenuAction::ExpandAll => {
                let open = matches!(a, MenuAction::ExpandAll);
                if let Some(w) = self.ws_mut() {
                    for i in w.items.iter_mut().filter(|i| i.is_folder()) {
                        i.expanded = open;
                    }
                }
                self.data.save();
            }
        }
        cx.notify();
    }

    /// Execute the action stored in a Confirm modal.
    pub fn confirm_action(&mut self, a: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        match a {
            MenuAction::ItemDelete(id) => self.delete_item(&id, window, cx),
            MenuAction::WsDelete(id) => {
                self.data.workspaces.retain(|w| w.id != id);
                if self.cur_ws.as_deref() == Some(id.as_str()) {
                    self.cur_ws = None;
                }
                self.data.save();
            }
            other => self.run_action(other, window, cx),
        }
        cx.notify();
    }

    // ---- modals ----------------------------------------------------------

    pub fn open_name_modal(&mut self, kind: NameKind, initial: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.modal_input.update(cx, |s, cx| {
            s.set_value(initial.to_string(), window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(Modal::Name(kind));
        cx.notify();
    }

    pub fn show_text(&mut self, title: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter("json", cx);
            s.set_value(text.to_string(), window, cx)
        });
        self.modal = Some(Modal::Text(title.to_string()));
        cx.notify();
    }

    pub fn confirm_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.modal.clone() else { return };
        let name = self.modal_input.read(cx).value().trim().to_string();
        match m {
            Modal::Name(k) => {
                if name.is_empty() {
                    return;
                }
                self.modal = None;
                let is_delay = matches!(k, NameKind::SendDelay);
                match k {
                    NameKind::SendDelay | NameKind::SendRepeat => match name.parse::<u64>() {
                        Ok(n) if n > 0 => {
                            if is_delay {
                                self.send_after(n, window, cx)
                            } else {
                                self.start_repeat(n, window, cx)
                            }
                        }
                        _ => self.toast("Enter a whole number of seconds", cx),
                    },
                    NameKind::NewWorkspace => self.create_workspace(&name, window, cx),
                    NameKind::RenameWorkspace(id) => {
                        if let Some(w) = self.data.workspaces.iter_mut().find(|w| w.id == id) {
                            w.name = name;
                        }
                        self.data.save();
                    }
                    NameKind::NewRequest(p, proto) => self.create_request(&name, p, proto, window, cx),
                    NameKind::NewFolder(p) => self.create_folder(&name, p, cx),
                    NameKind::RenameItem(id) => {
                        if let Some(i) = self.ws_mut().and_then(|w| w.item_mut(&id)) {
                            i.name = name;
                        }
                        self.data.save();
                    }
                    NameKind::NewEnv => {
                        let env = Environment {
                            id: new_id("env"),
                            name,
                            data: "{\n  \n}".into(),
                            color: 0x7d69cb,
                        };
                        let id = env.id.clone();
                        if let Some(w) = self.ws_mut() {
                            w.environments.push(env);
                        }
                        self.env_sel = Some(id);
                        self.data.save();
                        self.modal = Some(Modal::Env);
                        self.sync_env_editor(window, cx);
                    }
                    NameKind::RenameEnv(id) => {
                        if let Some(e) = self
                            .ws_mut()
                            .and_then(|w| w.environments.iter_mut().find(|e| e.id == id))
                        {
                            e.name = name;
                        }
                        self.data.save();
                        self.modal = Some(Modal::Env);
                    }
                }
            }
            Modal::Import => {
                let t = self.modal_editor.read(cx).value().to_string();
                self.import_text(&t, window, cx);
            }
            Modal::Confirm(_, a) => self.confirm_action(a, window, cx),
            _ => self.modal = None,
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        // closing a name dialog opened from the env manager should return to it
        if let Some(Modal::Name(NameKind::NewEnv | NameKind::RenameEnv(_))) = &self.modal {
            self.modal = Some(Modal::Env);
        } else {
            self.modal = None;
        }
        cx.notify();
    }

    pub fn open_env_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.env_sel = self.ws().and_then(|w| w.active_env.clone());
        if let (Some(sel), Some(w)) = (&self.env_sel, self.ws())
            && !w.environments.iter().any(|e| &e.id == sel)
        {
            self.env_sel = None;
        }
        self.sync_env_editor(window, cx);
        self.modal = Some(Modal::Env);
        cx.notify();
    }

    /// Load the selected environment's JSON into the modal editor.
    pub fn sync_env_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = match (&self.env_sel, self.ws()) {
            (None, Some(w)) => w.base_env.clone(),
            (Some(id), Some(w)) => w
                .environments
                .iter()
                .find(|e| &e.id == id)
                .map(|e| e.data.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.env_error = serde_json::from_str::<serde_json::Value>(&text)
            .err()
            .map(|e| e.to_string());
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter("json", cx);
            s.set_value(text, window, cx);
        });
    }

    fn on_modal_editor_change(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.modal, Some(Modal::Env)) {
            return;
        }
        let text = self.modal_editor.read(cx).value().to_string();
        self.env_error = serde_json::from_str::<serde_json::Value>(&text)
            .err()
            .map(|e| e.to_string());
        let sel = self.env_sel.clone();
        if self.env_error.is_none() {
            if let Some(w) = self.ws_mut() {
                match sel {
                    None => w.base_env = text,
                    Some(id) => {
                        if let Some(e) = w.environments.iter_mut().find(|e| e.id == id) {
                            e.data = text;
                        }
                    }
                }
            }
            self.data.save();
        }
        cx.notify();
    }

    pub fn set_dark(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        let name = if dark { "default" } else { "studio-light" };
        self.set_theme(name, window, cx);
    }

    /// Select a theme by name and re-skin the whole app.
    pub fn set_theme(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.data.settings.theme = name.to_string();
        self.refresh_theme(window, cx);
    }

    /// Recompute the palette from settings (+ system appearance when auto-detect is on).
    pub fn refresh_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sys_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        self.pal = Pal::by_name(&effective_theme(&self.data.settings, sys_dark));
        self.data.settings.dark = self.pal.dark;
        gpui_component::Theme::change(
            if self.pal.dark {
                gpui_component::ThemeMode::Dark
            } else {
                gpui_component::ThemeMode::Light
            },
            Some(window),
            cx,
        );
        apply_theme(&self.pal, cx);
        self.data.save();
        cx.notify();
    }
}

pub fn effective_theme(s: &Settings, system_dark: bool) -> String {
    if s.auto_theme {
        if system_dark {
            s.dark_theme.clone()
        } else {
            s.light_theme.clone()
        }
    } else if s.theme.is_empty() {
        // settings saved before themes existed: fall back to the old dark flag
        (if s.dark { "default" } else { "studio-light" }).to_string()
    } else {
        s.theme.clone()
    }
}

/// Push Insomnia's tokens into gpui-component's global theme so its inputs and
/// editors match the rest of the UI (11px base font, hl-* borders).
fn script_timeline(label: &str, out: &script::ScriptOut, tl: &mut Vec<(char, String)>) {
    for l in &out.logs {
        tl.push(('*', format!("[{label}] {l}")));
    }
    for (name, ok, msg) in &out.tests {
        if *ok {
            tl.push(('+', format!("✓ {name}")));
        } else {
            tl.push(('!', format!("✗ {name}: {msg}")));
        }
    }
    if let Some(e) = &out.error {
        tl.push(('!', format!("[{label}] {e}")));
    }
}

pub fn apply_theme(pal: &Pal, cx: &mut gpui::App) {
    let theme = gpui_component::Theme::global_mut(cx);
    theme.font_size = crate::ui::rem(1.0);
    theme.mono_font_size = crate::ui::rem(1.0);
    theme.radius = gpui::px(1.4);
    theme.background = pal.bg;
    theme.foreground = pal.text;
    theme.border = pal.hl_sm;
    theme.input = pal.hl_sm;
    theme.muted_foreground = pal.muted;
    theme.popover = pal.bg;
    theme.ring = pal.hl_md;
}

fn seed_data(mut data: Data) -> Data {
    let mut w = Workspace::new("My Collection");
    w.base_env = "{\n  \"base_url\": \"https://httpbin.org\"\n}".into();
    let folder = new_id("fld");
    w.items.push(Item {
        id: folder.clone(),
        parent: None,
        name: "Examples".into(),
        expanded: true,
        kind: ItemKind::Folder,
    });
    let get = RequestData {
        url: "{{ _.base_url }}/get".into(),
        params: vec![Pair::new("hello", "world")],
        ..Default::default()
    };
    let get_id = new_id("req");
    w.items.push(Item {
        id: get_id.clone(),
        parent: Some(folder.clone()),
        name: "Get something".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(get)),
    });
    let post = RequestData {
        method: "POST".into(),
        url: "{{ _.base_url }}/post".into(),
        body_kind: BodyKind::Json,
        body_text: "{\n  \"name\": \"insomnia-rs\"\n}".into(),
        ..Default::default()
    };
    w.items.push(Item {
        id: new_id("req"),
        parent: Some(folder),
        name: "Post JSON".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(post)),
    });
    w.active_request = Some(get_id);
    data.workspaces.push(w);
    data
}

#[cfg(test)]
mod pill_tests {
    use super::{env_paths, pillify};

    #[test]
    fn pills_mark_defined_and_missing_variables() {
        let env = serde_json::json!({"base_url": "https://x.test"});
        let c = pillify("{{ _.base_url }}/a?b={{ nope }}&id={% uuid %}&open={{ ", &env);
        let t = c.tokens();
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].token().id().as_ref(), "ok");
        assert_eq!(t[0].token().label().as_ref(), "base_url");
        assert_eq!(t[1].token().id().as_ref(), "missing");
        assert_eq!(t[2].token().label().as_ref(), "uuid");
        assert_eq!(
            c.text().as_ref(),
            "{{ _.base_url }}/a?b={{ nope }}&id={% uuid %}&open={{ "
        );
    }

    #[test]
    fn env_paths_are_dotted() {
        let mut out = vec![];
        env_paths(&serde_json::json!({"a": {"b": 1}, "c": 2}), "", 0, &mut out);
        out.sort();
        assert_eq!(out, vec!["_.a", "_.a.b", "_.c"]);
    }
}

#[cfg(test)]
mod helper_tests {
    use super::{effective_theme, env_paths, script_timeline, seed_data};
    use crate::model::{Data, Settings};
    use crate::script::ScriptOut;

    fn settings() -> Settings {
        Settings {
            auto_theme: false,
            theme: String::new(),
            dark: false,
            light_theme: "light-x".into(),
            dark_theme: "dark-x".into(),
            ..Default::default()
        }
    }

    #[test]
    fn effective_theme_follows_system_when_auto() {
        let mut s = settings();
        s.auto_theme = true;
        assert_eq!(effective_theme(&s, true), "dark-x");
        assert_eq!(effective_theme(&s, false), "light-x");
    }

    #[test]
    fn effective_theme_uses_explicit_theme_or_legacy_dark_flag() {
        let mut s = settings();
        s.theme = "solarized".into();
        assert_eq!(effective_theme(&s, true), "solarized");
        s.theme.clear();
        s.dark = true;
        assert_eq!(effective_theme(&s, false), "default");
        s.dark = false;
        assert_eq!(effective_theme(&s, false), "studio-light");
    }

    #[test]
    fn env_paths_stop_at_depth_three() {
        let mut out = vec![];
        env_paths(&serde_json::json!({"a": {"b": {"c": {"d": 1}}}}), "", 0, &mut out);
        out.sort();
        assert_eq!(out, vec!["_.a", "_.a.b", "_.a.b.c", "_.a.b.c.d"]);
        // non-objects produce nothing
        let mut none = vec![];
        env_paths(&serde_json::json!([1, 2]), "", 0, &mut none);
        assert!(none.is_empty());
    }

    #[test]
    fn script_timeline_labels_logs_tests_and_errors() {
        let out = ScriptOut {
            request: serde_json::Value::Null,
            env: serde_json::Value::Null,
            logs: vec!["hello".into()],
            tests: vec![
                ("ok test".into(), true, String::new()),
                ("bad".into(), false, "expected 200".into()),
            ],
            error: Some("boom".into()),
        };
        let mut tl = vec![];
        script_timeline("pre", &out, &mut tl);
        let texts: Vec<(char, &str)> = tl.iter().map(|(c, s)| (*c, s.as_str())).collect();
        assert_eq!(
            texts,
            vec![
                ('*', "[pre] hello"),
                ('+', "✓ ok test"),
                ('!', "✗ bad: expected 200"),
                ('!', "[pre] boom"),
            ]
        );
    }

    #[test]
    fn seed_data_creates_an_example_collection() {
        let data = seed_data(Data::default());
        let ws = data.workspaces.first().expect("one seeded workspace");
        assert_eq!(ws.name, "My Collection");
        assert!(ws.base_env.contains("https://httpbin.org"));
        assert_eq!(ws.visible("").len(), 3, "folder plus two requests");
    }
}
