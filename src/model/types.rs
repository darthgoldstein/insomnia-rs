//! Plain data types of the model: requests, items, environments, settings.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pair {
    pub id: String,
    pub name: String,
    pub value: String,
    pub enabled: bool,
    #[serde(default)]
    pub description: String,
}

impl Pair {
    pub fn new(name: &str, value: &str) -> Self {
        Pair {
            id: new_id("pair"),
            name: name.into(),
            value: value.into(),
            enabled: true,
            description: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum BodyKind {
    #[default]
    None,
    Json,
    FormUrlEncoded,
    Multipart,
    Graphql,
    Xml,
    Yaml,
    Text,
    /// The request body is the bytes of the file whose path is in the body text.
    File,
}

impl BodyKind {
    pub const ALL: [BodyKind; 9] = [
        BodyKind::None,
        BodyKind::Json,
        BodyKind::FormUrlEncoded,
        BodyKind::Multipart,
        BodyKind::Graphql,
        BodyKind::Xml,
        BodyKind::Yaml,
        BodyKind::Text,
        BodyKind::File,
    ];
    pub fn label(self) -> &'static str {
        match self {
            BodyKind::None => "No Body",
            BodyKind::Json => "JSON",
            BodyKind::FormUrlEncoded => "Form URL Encoded",
            BodyKind::Multipart => "Multipart Form",
            BodyKind::Graphql => "GraphQL",
            BodyKind::Xml => "XML",
            BodyKind::Yaml => "YAML",
            BodyKind::Text => "Plain Text",
            BodyKind::File => "Binary File",
        }
    }
    pub fn content_type(self) -> Option<&'static str> {
        match self {
            BodyKind::None => None,
            BodyKind::Json | BodyKind::Graphql => Some("application/json"),
            BodyKind::FormUrlEncoded => Some("application/x-www-form-urlencoded"),
            BodyKind::Multipart => Some("multipart/form-data"),
            BodyKind::Xml => Some("application/xml"),
            BodyKind::Yaml => Some("application/yaml"),
            BodyKind::Text => Some("text/plain"),
            BodyKind::File => Some("application/octet-stream"),
        }
    }
    pub fn language(self) -> &'static str {
        match self {
            BodyKind::Json | BodyKind::Graphql => "json",
            BodyKind::Xml => "html",
            BodyKind::Yaml => "yaml",
            _ => "plaintext",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AuthKind {
    #[default]
    None,
    /// Use the nearest folder's auth (Insomnia's "Inherit").
    Inherit,
    Basic,
    Bearer,
    ApiKey,
    Digest,
    OAuth2,
}

impl AuthKind {
    pub const ALL: [AuthKind; 7] = [
        AuthKind::None,
        AuthKind::Inherit,
        AuthKind::Basic,
        AuthKind::Digest,
        AuthKind::Bearer,
        AuthKind::OAuth2,
        AuthKind::ApiKey,
    ];
    pub fn label(self) -> &'static str {
        match self {
            AuthKind::None => "No Authentication",
            AuthKind::Inherit => "Inherit from Folder",
            AuthKind::Basic => "Basic Auth",
            AuthKind::Bearer => "Bearer Token",
            AuthKind::ApiKey => "API Key",
            AuthKind::Digest => "Digest Auth",
            AuthKind::OAuth2 => "OAuth 2.0",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Auth {
    pub kind: AuthKind,
    /// Basic: username / ApiKey: key name
    pub a: String,
    /// Basic: password / Bearer: token / ApiKey: value
    pub b: String,
    /// Bearer: prefix (default "Bearer") / ApiKey: "header" or "query"
    pub c: String,
    /// OAuth 2: scope
    #[serde(default)]
    pub d: String,
    /// OAuth 2: username (password grant)
    #[serde(default)]
    pub e: String,
    /// OAuth 2: password (password grant)
    #[serde(default)]
    pub f: String,
    /// OAuth 2: grant type, "client_credentials" or "password"
    #[serde(default)]
    pub g: String,
    pub disabled: bool,
}

/// What kind of request this is (Insomnia has HTTP, WebSocket and gRPC request types).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReqProto {
    #[default]
    Http,
    Ws,
    Grpc,
}

/// Settings shared by the requests inside a folder: Insomnia's folder headers, auth and pre/post scripts.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FolderSettings {
    #[serde(default)]
    pub headers: Vec<Pair>,
    #[serde(default)]
    pub auth: Auth,
    #[serde(default)]
    pub pre_script: String,
    #[serde(default)]
    pub post_script: String,
    /// JSON environment that applies to the requests in this folder. Empty when the folder has none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub environment: String,
}

impl FolderSettings {
    /// Whether nothing is set, so there is nothing to save for the folder.
    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
            && self.auth.kind == AuthKind::None
            && self.pre_script.is_empty()
            && self.post_script.is_empty()
            && self.environment.is_empty()
    }
}

/// Colours an environment can take in the environment manager.
pub const ENV_COLORS: [u32; 6] = [0x7c42fa, 0x2b8be6, 0x2fb344, 0xf59f00, 0xe03131, 0x868e96];

/// Serde default for switches that are on unless a saved file turns them off.
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RequestData {
    pub method: String,
    pub url: String,
    pub params: Vec<Pair>,
    #[serde(default)]
    pub path_params: Vec<Pair>,
    pub headers: Vec<Pair>,
    pub body_kind: BodyKind,
    pub body_text: String,
    /// GraphQL variables JSON
    pub body_vars: String,
    pub body_form: Vec<Pair>,
    pub auth: Auth,
    pub description: String,
    pub follow_redirects: bool,
    /// Per-request cookie switches (Insomnia's request settings). Each applies only while the matching app setting is on.
    #[serde(default = "yes")]
    pub send_cookies: bool,
    #[serde(default = "yes")]
    pub store_cookies: bool,
    #[serde(default)]
    pub pre_script: String,
    #[serde(default)]
    pub post_script: String,
    #[serde(default)]
    pub proto: ReqProto,
    /// gRPC: path of the `.proto` file, or several separated by `;`
    #[serde(default)]
    pub grpc_proto: String,
    /// gRPC: folders where the proto files' imports are looked up, separated by `;`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub grpc_includes: String,
    /// gRPC: take the services from the server's reflection service instead of proto files
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grpc_reflect: bool,
    /// gRPC: selected method, e.g. "/pkg.Service/Method"
    #[serde(default)]
    pub grpc_method: String,
    /// Check the server certificate (on by default) for HTTP, WebSocket and gRPC. Off accepts any certificate for
    /// this request.
    #[serde(default = "yes", alias = "ws_verify_tls")]
    pub verify_tls: bool,
    /// HTTP: the proxy for this request. `None` uses the app's proxy setting, an empty string sends directly, and
    /// anything else is the proxy address (the app's no-proxy list does not apply to it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
}

impl RequestData {
    /// The key a gRPC request's compiled services are kept under: its server for reflection, otherwise its proto
    /// files and include folders.
    pub fn grpc_source_key(&self) -> String {
        if self.grpc_reflect {
            format!("reflect:{}", self.url.trim())
        } else if self.grpc_includes.trim().is_empty() {
            self.grpc_proto.clone()
        } else {
            format!("{}|{}", self.grpc_proto, self.grpc_includes)
        }
    }

    /// The app settings with this request's own proxy choice applied.
    pub fn with_proxy(&self, settings: &Settings) -> Settings {
        let mut s = settings.clone();
        if let Some(proxy) = &self.proxy {
            s.proxy = proxy.trim().to_string();
            s.no_proxy = String::new();
        }
        s
    }

    /// Text of the sidebar/tab badge: the HTTP method, "WS" or "GRPC".
    pub fn badge(&self) -> String {
        match self.proto {
            ReqProto::Http => self.method.clone(),
            ReqProto::Ws => "WS".into(),
            ReqProto::Grpc => "GRPC".into(),
        }
    }
}

impl Default for RequestData {
    fn default() -> Self {
        RequestData {
            method: "GET".into(),
            url: String::new(),
            params: vec![],
            path_params: vec![],
            headers: vec![],
            body_kind: BodyKind::None,
            body_text: String::new(),
            body_vars: String::new(),
            body_form: vec![],
            auth: Auth {
                c: "Bearer".into(),
                ..Default::default()
            },
            description: String::new(),
            follow_redirects: true,
            send_cookies: true,
            store_cookies: true,
            pre_script: String::new(),
            post_script: String::new(),
            proto: ReqProto::Http,
            grpc_proto: String::new(),
            grpc_includes: String::new(),
            grpc_reflect: false,
            grpc_method: String::new(),
            verify_tls: true,
            proxy: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ItemKind {
    Folder,
    Request(Box<RequestData>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub parent: Option<String>,
    pub name: String,
    pub expanded: bool,
    pub kind: ItemKind,
}

impl Item {
    pub fn is_folder(&self) -> bool {
        matches!(self.kind, ItemKind::Folder)
    }
    pub fn req(&self) -> Option<&RequestData> {
        match &self.kind {
            ItemKind::Request(r) => Some(r),
            _ => None,
        }
    }
    pub fn req_mut(&mut self) -> Option<&mut RequestData> {
        match &mut self.kind {
            ItemKind::Request(r) => Some(r),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Environment {
    pub id: String,
    pub name: String,
    /// JSON text, exactly what the user typed
    pub data: String,
    pub color: u32,
    /// Private environments stay out of git sync: the shared copy of a collection leaves them out.
    #[serde(default)]
    pub private: bool,
    /// The environment this one is nested in (a sub-environment of a sub-environment). `None` puts it directly
    /// under the base environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct MockRoute {
    pub id: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub body: String,
    pub content_type: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ClientCert {
    pub id: String,
    pub host: String,
    /// A PEM certificate, or a PKCS#12 bundle (`.p12`, `.pfx`) that holds the key too.
    pub cert: String,
    /// A PEM private key; empty for a PKCS#12 bundle.
    pub key: String,
    /// Unlocks an encrypted key or a PKCS#12 bundle.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub passphrase: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cookie {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Keyboard shortcut overrides: action name (such as `SendRequest`) to keystroke (such as `cmd-shift-s`).
    /// An override that does not parse is ignored and the default stays.
    pub shortcuts: std::collections::BTreeMap<String, String>,
    /// Plugin file names switched off in Preferences → Plugins. Requests and tags do not run them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_plugins: Vec<String>,
    pub git_dir: String,
    /// Keep Git logins in the system keychain when the repository names no credential helper of its own.
    pub git_keychain: bool,
    pub mock_port: u16,
    pub theme: String,
    pub auto_theme: bool,
    pub light_theme: String,
    pub dark_theme: String,
    pub proxy: String,
    pub no_proxy: String,
    pub max_redirects: usize,
    pub dark: bool,
    pub timeout_secs: u64,
    pub follow_redirects: bool,
    pub validate_ssl: bool,
    pub send_cookies: bool,
    pub store_cookies: bool,
    pub horizontal_layout: bool,
    pub sidebar_width: f32,
    pub pane_ratio: f32,
    pub ui_scale: f32,
    pub user_agent: String,
    /// The code editors' text size in pixels, set apart from the interface's own size.
    pub editor_font_size: u32,
    /// Spaces a Tab inserts in the code editors.
    pub editor_tab_size: usize,
    /// Wrap long lines in the code editors instead of scrolling sideways.
    pub editor_wrap: bool,
    /// Show line numbers in the code editors.
    pub editor_line_numbers: bool,
    /// Show switches, spinners and other moving parts in their final state instead of animating them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reduce_motion: bool,
    /// Ask GitHub at startup whether a newer release exists.
    pub check_updates: bool,
}

impl Settings {
    /// The editor text size in pixels, held to 8–32.
    pub fn editor_font_px(&self) -> f32 {
        self.editor_font_size.clamp(8, 32) as f32
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            git_dir: String::new(),
            git_keychain: true,
            mock_port: 4010,
            shortcuts: Default::default(),
            disabled_plugins: Vec::new(),
            theme: String::new(),
            auto_theme: false,
            light_theme: "default-light".into(),
            dark_theme: "default".into(),
            proxy: String::new(),
            no_proxy: String::new(),
            max_redirects: 10,
            dark: true,
            timeout_secs: 30,
            follow_redirects: true,
            validate_ssl: true,
            send_cookies: true,
            store_cookies: true,
            horizontal_layout: true,
            sidebar_width: 280.0,
            pane_ratio: 0.5,
            ui_scale: 1.0,
            user_agent: format!("rustomnia/{}", env!("CARGO_PKG_VERSION")),
            editor_font_size: 11,
            editor_tab_size: 2,
            editor_wrap: true,
            editor_line_numbers: true,
            reduce_motion: false,
            check_updates: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Data {
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default)]
    pub settings: Settings,
    /// The file's secrets are in the system secret store, not in the file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secrets_in_store: bool,
    /// Why the secret store could not be read when this data was loaded. While set, saves keep the secrets in
    /// the file and leave the store alone, so nothing in it is overwritten.
    #[serde(skip)]
    pub secrets_unavailable: Option<String>,
}

impl Data {
    /// Load the app's data file. Returns the data and a message for the user when the file was corrupt.
    pub fn load() -> (Data, Option<String>) {
        let (mut data, notice) = Self::from_load(load_from(&data_path()));
        let secret_notice = data.load_secrets(secrets::store());
        (data, notice.or(secret_notice))
    }

    /// Put the secrets back from `store` when the file says they are there. Returns a message for the user when
    /// they could not be read.
    pub fn load_secrets(&mut self, store: &dyn secrets::SecretStore) -> Option<String> {
        if !self.secrets_in_store {
            return None;
        }
        match secrets::load_map(store) {
            Ok(map) => {
                secrets::merge(self, &map);
                None
            }
            Err(e) => {
                let msg = format!(
                    "Your passwords and tokens could not be read from the system secret store ({e}). Requests that \
                     need them will be sent without them until the store is available again."
                );
                self.secrets_unavailable = Some(e);
                Some(msg)
            }
        }
    }

    /// What the app starts with for a load result, and the message to show when the file was corrupt.
    pub fn from_load(result: LoadResult) -> (Data, Option<String>) {
        match result {
            LoadResult::Missing => (Data::default(), None),
            LoadResult::Loaded(d) => (*d, None),
            LoadResult::Corrupt { backup, error } => {
                let notice = match backup {
                    Some(b) => format!(
                        "Your data file could not be read ({error}). It was kept at {}.",
                        b.display()
                    ),
                    None => format!("Your data file could not be read ({error}) and could not be moved aside."),
                };
                (Data::default(), Some(notice))
            }
        }
    }

    pub fn save(&self) {
        // the offscreen screenshot hook must never touch the user's real data
        #[cfg(feature = "screenshots")]
        if std::env::var_os("RUSTOMNIA_SHOT").is_some() {
            return;
        }
        self.save_to(&data_path());
    }

    /// Write the data to `path`, keeping rotated backups of the previous file, with the secrets in the system
    /// secret store.
    pub fn save_to(&self, path: &std::path::Path) {
        self.save_with(path, secrets::store());
    }

    /// Write the data to `path` with its secrets in `store`. When the store cannot take them, or could not be
    /// read at load, they stay in the file.
    pub fn save_with(&self, path: &std::path::Path, store: &dyn secrets::SecretStore) {
        rotate_backups(path, BACKUP_INTERVAL);
        let (scrubbed, map) = secrets::split(self);
        let out = if self.secrets_unavailable.is_some() {
            // The store still holds the secrets it had: keep pointing at it, and keep anything typed since in the
            // file, where it wins over the store's copy when the store is back.
            Data {
                secrets_in_store: true,
                ..self.clone()
            }
        } else if secrets::save_map_if_changed(store, &map).is_ok() {
            Data {
                secrets_in_store: true,
                ..scrubbed
            }
        } else {
            Data {
                secrets_in_store: false,
                ..self.clone()
            }
        };
        if let Ok(s) = serde_json::to_string_pretty(&Envelope {
            format_version: FORMAT_VERSION,
            data: &out,
        }) {
            let _ = write_atomic(path, s.as_bytes());
        }
        if out.secrets_in_store {
            scrub_backups(path);
        }
    }
}

#[cfg(test)]
mod load_tests {
    use super::*;
    use crate::model::storage::LoadResult;
    use std::path::PathBuf;

    #[test]
    fn a_missing_or_good_file_loads_without_a_notice() {
        let (d, notice) = Data::from_load(LoadResult::Missing);
        assert!(d.workspaces.is_empty() && notice.is_none());
        let good = Data { ..Data::default() };
        let (d, notice) = Data::from_load(LoadResult::Loaded(Box::new(good)));
        assert!(d.workspaces.is_empty() && notice.is_none());
    }

    #[test]
    fn a_corrupt_file_that_was_moved_aside_says_where() {
        let (d, notice) = Data::from_load(LoadResult::Corrupt {
            backup: Some(PathBuf::from("/x/data.json.corrupt-1")),
            error: "bad json".into(),
        });
        assert!(d.workspaces.is_empty());
        assert_eq!(
            notice.unwrap(),
            "Your data file could not be read (bad json). It was kept at /x/data.json.corrupt-1."
        );
    }

    #[test]
    fn a_corrupt_file_that_could_not_be_moved_says_so() {
        let (_, notice) = Data::from_load(LoadResult::Corrupt {
            backup: None,
            error: "cannot read: denied".into(),
        });
        assert_eq!(
            notice.unwrap(),
            "Your data file could not be read (cannot read: denied) and could not be moved aside."
        );
    }
}
