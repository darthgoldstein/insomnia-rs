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

mod completions;
use completions::BodyCompletions;
pub use completions::BodyHints;
#[cfg(test)]
pub(crate) mod completions_for_test {
    pub(crate) use super::completions::{BodyCompletions, body_suggestions};
}
mod helpers;
use helpers::*;
pub(crate) use helpers::{effective_theme, env_paths, pill_preview_text};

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
        QuickOpen,
        Quit,
        FocusNext,
        FocusPrev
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

#[derive(Debug, Clone)]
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
    /// Header Tools menu: the collection runner, the mock server and the client certificates.
    OpenRunner,
    /// Choose the runner's data file.
    RunnerPickData,
    /// Open or close one runner result's details.
    RunnerToggle(usize),
    /// Stop the run between requests.
    RunnerStop,
    OpenMock,
    OpenCerts,
    ItemRename(String),
    ItemSettings(String),
    FolderSettings(String),
    ItemDuplicate(String),
    ItemDelete(String),
    ItemCopyCurl(String),
    ItemGenerateCode(String),
    SendNow,
    GenerateCode,
    SetPreview(bool),
    SaveResponse,
    SaveResponseAs,
    CopyResponseHeaders,
    ShowHistory(usize),
    AddCert,
    MockToggle,
    PluginsOpen,
    PluginsExample,
    GrpcLoad,
    GrpcPick,
    GrpcSelect(usize),
    GitRun(&'static str),
    /// Check out this branch and load its copy of the collection.
    GitSwitch(String),
    /// Flip whether Git logins go to the system keychain.
    GitKeychain,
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
    /// Ask for a name, then make a mock server workspace.
    NewMock,
    ImportDialog,
    ImportClipboard,
    PrettifyBody,
    CopyResponse,
    CopyCurl,
    ClearCookies,
    DeleteCookie(usize),
    DeleteEnv(String),
    /// Nest an environment in another one (`None` puts it directly under the base environment).
    SetEnvParent(String, Option<String>),
    /// Move an item and its children into another collection (item id, collection id).
    MoveToWorkspace(String, String),
    CollapseAll,
    ExpandAll,
    /// Run one of the app menu's actions, named by its gpui action name: the in-window menu on Linux and Windows.
    Command(&'static str),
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

#[derive(Debug)]
pub struct MenuState {
    pub pos: Point<Pixels>,
    pub items: Vec<MenuItemDef>,
    pub min_width: f32,
}

#[derive(Clone, Debug)]
pub enum NameKind {
    NewWorkspace,
    NewMock,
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
    /// ⌘P: find a request in the open collection by name or URL.
    QuickOpen,
    Cookies,
    Settings,
    /// Settings for the folder with this id.
    FolderSettings(String),
    /// Per-request settings for the request with this id.
    RequestSettings(String),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Which iteration of the run this row belongs to, from 0.
    pub iteration: usize,
    /// Each script test's result and name, in the order they ran.
    pub tests: Vec<(bool, String)>,
}

/// The `{{` variable popup under the URL field.
#[derive(Clone, Debug)]
pub struct Autocomplete {
    pub items: Vec<String>,
    pub sel: usize,
    /// byte offset of the `{{` or `{%` being completed
    pub start: usize,
    /// true when completing a `{% tag %}`, false for a `{{ variable }}`
    pub tag: bool,
    /// The field being completed: the URL bar or a key/value row's value.
    pub target: Entity<InputState>,
}

#[derive(Debug)]
pub struct Rustomnia {
    pub data: Data,
    /// The operating system, behind a trait so tests can record calls.
    pub host: std::sync::Arc<dyn crate::platform::Host>,
    pub cur_ws: Option<String>,
    pub pal: Pal,

    pub dash_filter: Entity<InputState>,

    pub filter: Entity<InputState>,
    /// The Quick Open box (⌘P).
    pub quick_input: Entity<InputState>,
    pub sidebar_visible: bool,
    pub tabs: Vec<String>,
    pub blanks: Vec<KvRow>,
    pub show_desc: bool,
    pub bulk: bool,
    pub bulk_editor: Entity<EditorState>,
    pub path_rows: Vec<(String, Entity<InputState>)>,
    pub path_subs: Vec<Subscription>,
    pub resp_filter: Entity<InputState>,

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
    /// Console tab: also show the sent request body and the response body.
    pub console_full: bool,
    pub resp_view: Entity<EditorState>,

    pub responses: HashMap<String, Response>,
    /// The PDF preview of the response on screen, drawn off the main thread.
    pub pdf_preview: Option<PdfPreview>,
    /// What the body editor suggests; the body tab refreshes it each time it is drawn.
    pub body_hints: std::rc::Rc<std::cell::RefCell<BodyHints>>,
    /// GraphQL schemas fetched for each request, by request id.
    pub gql_schemas: HashMap<String, std::rc::Rc<http::GqlSchema>>,
    /// The request whose schema is being fetched.
    pub gql_fetching: Option<String>,
    /// The editor options last applied to the code editors: tab size, wrap and line numbers.
    pub editor_options: Option<(usize, bool, bool)>,
    pub sending: HashSet<String>,
    pub send_gen: HashMap<String, u64>,
    pub history: HashMap<String, Vec<Response>>,
    pub repeat_gen: u64,
    /// Where request and response plugins are read from. Tests point this at a scratch folder.
    pub plugin_dir: std::path::PathBuf,
    pub repeat_secs: Option<u64>,

    pub menu: Option<MenuState>,
    pub modal: Option<Modal>,
    pub modal_input: Entity<InputState>,
    /// Folder settings dialog: headers as `Name: value` lines, the two scripts, and the auth fields.
    pub folder_headers: Entity<EditorState>,
    pub folder_pre: Entity<EditorState>,
    pub folder_post: Entity<EditorState>,
    /// The folder's environment, as JSON text.
    pub folder_env: Entity<EditorState>,
    pub folder_auth_a: Entity<InputState>,
    pub folder_auth_b: Entity<InputState>,
    pub folder_auth_kind: AuthKind,
    pub proxy_input: Entity<InputState>,
    pub cert_inputs: Vec<Entity<InputState>>,
    pub mock_inputs: Vec<Entity<InputState>>,
    pub mock: Option<crate::mock::MockServer>,
    /// The workspace whose routes the running mock server serves.
    pub mock_ws: Option<String>,
    /// live WebSocket connections, by request id
    pub ws_conns: HashMap<String, crate::ws::WsConn>,
    /// WebSocket requests whose message editor holds hex bytes for a binary frame.
    pub ws_binary: HashSet<String>,
    /// Messages sent per WebSocket request, newest last, for the "recent" row.
    pub ws_history: HashMap<String, Vec<String>>,
    /// The message log's list: only the rows in view are drawn, and it follows new rows while scrolled to the end.
    pub log_list: ListState,
    /// Which log the list was last laid out for (its address), so a different log starts afresh.
    pub log_key: usize,
    /// Live client-streaming and bidirectional gRPC calls, one per request.
    pub grpc_streams: HashMap<String, crate::grpc::GrpcStream>,
    /// gRPC: `.proto` path input of the active request
    pub grpc_input: Entity<InputState>,
    /// The import folders of a gRPC request's proto files.
    pub grpc_include_input: Entity<InputState>,
    pub ac: Option<Autocomplete>,
    /// compiled protos by path (descriptor pool + methods) or the compile error
    pub grpc_cache: HashMap<String, Result<(prost_reflect::DescriptorPool, Vec<crate::grpc::MethodInfo>), String>>,
    pub grpc_busy: HashSet<String>,
    /// The source key whose services are being fetched through server reflection.
    pub grpc_reflecting: Option<String>,
    /// The cancel switch of each request's unary or server-streaming call while it runs.
    pub grpc_cancel: HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// last gRPC result per request: (status line, body text, is_error)
    pub grpc_results: HashMap<String, (String, String, bool)>,
    pub runner: Vec<RunRow>,
    pub runner_running: bool,
    pub runner_gen: u64,
    /// The runner's iteration count, delay between requests (ms) and data file.
    pub runner_inputs: Vec<Entity<InputState>>,
    /// The variables of the iteration being run, layered over the environment while a run lasts.
    pub runner_data: Option<serde_json::Map<String, serde_json::Value>>,
    /// The iterations of the last run, for the results' headings.
    pub runner_iterations: usize,
    /// The result row whose details are open.
    pub runner_open: Option<usize>,
    pub git_inputs: Vec<Entity<InputState>>,
    pub git_log: String,
    /// The repository's branches, once listed.
    pub git_branches: Option<crate::gitsync::Branches>,
    /// The collection's changes since its last commit, once asked for.
    pub git_diff: Option<crate::gitsync::Diff>,
    pub noproxy_input: Entity<InputState>,
    /// The custom proxy address in a request's settings.
    pub req_proxy_input: Entity<InputState>,
    /// The request settings show the custom proxy address field.
    pub req_proxy_custom: bool,
    /// The cookie being edited in Manage Cookies, by its place in the jar; the jar's length means a new cookie.
    pub cookie_edit: Option<usize>,
    /// Domain, path, name and value fields of the cookie being edited.
    pub cookie_inputs: Vec<Entity<InputState>>,
    pub modal_editor: Entity<EditorState>,
    pub env_sel: Option<String>, // None = base env
    pub env_error: Option<String>,
    pub code_lang: usize,
    pub toast: Option<String>,
    /// What the URL pill under the pointer resolves to, shown under the URL bar.
    pub pill_preview: Option<String>,
    /// The URL pill whose editor is open: its byte range in the URL, its text and where it was drawn.
    pub pill_edit: Option<PillEdit>,
    /// Whether the field the suggestions belong to has focus, worked out each frame; the list shows only then.
    pub ac_shown: bool,
    pub toast_gen: u64,
    /// A newer release than this build, once the startup check has found one.
    pub newer_version: Option<String>,
    /// Typing waits to be written to disk until it pauses (see `save_soon`); counts the keystrokes that asked.
    pub save_gen: u64,
    pub save_pending: bool,
    pub drag: Option<Drag>,

    pub subs: Vec<Subscription>,
    pub row_subs: Vec<Subscription>,
    pub focus: FocusHandle,
    /// The shortcut being re-bound in Preferences, while its key is being pressed.
    pub shortcut_capture: Option<&'static str>,
}

#[derive(Debug)]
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
            .bg(rgb(ENV_COLORS[0]))
            .text_color(rgb(0xffffff))
            .text_sm()
            .child(self.label.clone())
    }
}

mod actions;
mod debug;
mod modals;
mod pipeline;
mod realtime;
mod rows;
mod send;
mod state;
mod theme;
/// A clicked URL pill, open for editing.
#[derive(Clone, Debug, PartialEq)]
pub struct PillEdit {
    pub range: std::ops::Range<usize>,
    pub raw: String,
    /// Where to open the editor: just under the pill, in window coordinates.
    pub at: Point<Pixels>,
}

/// A PDF response drawn as page images. `key` names the response it was drawn from.
#[derive(Clone, Debug)]
pub struct PdfPreview {
    pub key: (u64, usize, String),
    pub state: PdfState,
}

#[derive(Clone, Debug)]
pub enum PdfState {
    Drawing,
    Ready {
        pages: Vec<std::sync::Arc<Image>>,
        total: usize,
    },
    Failed(String),
}

use pipeline::*;
pub use theme::apply_theme;
mod tools;
mod tree;

#[cfg(test)]
mod view_spike {
    use super::Rustomnia;
    use gpui::TestAppContext;

    #[gpui::test]
    fn dashboard_builds_and_renders(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let window = cx.add_window(Rustomnia::new);
        cx.run_until_parked();
        let _ = window;
    }
}
