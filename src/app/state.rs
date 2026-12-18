//! Core state: construction, navigation between workspaces, requests and tabs, and the commit path from editors to data.
use super::*;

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
            host: std::sync::Arc::new(crate::platform::System),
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
    pub(super) fn wire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn clear_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn load_auth(&mut self, a: &Auth, window: &mut Window, cx: &mut Context<Self>) {
        self.auth_a.update(cx, |s, cx| s.set_value(a.a.clone(), window, cx));
        self.auth_b.update(cx, |s, cx| s.set_value(a.b.clone(), window, cx));
        self.auth_c.update(cx, |s, cx| s.set_value(a.c.clone(), window, cx));
        self.auth_d.update(cx, |s, cx| s.set_value(a.d.clone(), window, cx));
        self.auth_e.update(cx, |s, cx| s.set_value(a.e.clone(), window, cx));
        self.auth_f.update(cx, |s, cx| s.set_value(a.f.clone(), window, cx));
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

    pub(super) fn commit_noop(&mut self) {}
}
