//! Data model + persistence. Mirrors Insomnia's workspace / folder / request /
//! environment hierarchy, stored in a single JSON file.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn new_id(prefix: &str) -> String {
    format!("{}_{}", prefix, uuid::Uuid::new_v4().simple())
}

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
}

impl BodyKind {
    pub const ALL: [BodyKind; 8] = [
        BodyKind::None,
        BodyKind::Json,
        BodyKind::FormUrlEncoded,
        BodyKind::Multipart,
        BodyKind::Graphql,
        BodyKind::Xml,
        BodyKind::Yaml,
        BodyKind::Text,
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
    Basic,
    Bearer,
    ApiKey,
    Digest,
    OAuth2,
}

impl AuthKind {
    pub const ALL: [AuthKind; 6] = [
        AuthKind::None,
        AuthKind::Basic,
        AuthKind::Digest,
        AuthKind::Bearer,
        AuthKind::OAuth2,
        AuthKind::ApiKey,
    ];
    pub fn label(self) -> &'static str {
        match self {
            AuthKind::None => "No Authentication",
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
    #[serde(default)]
    pub pre_script: String,
    #[serde(default)]
    pub post_script: String,
    #[serde(default)]
    pub proto: ReqProto,
    /// gRPC: path of the `.proto` file
    #[serde(default)]
    pub grpc_proto: String,
    /// gRPC: selected method, e.g. "/pkg.Service/Method"
    #[serde(default)]
    pub grpc_method: String,
}

impl RequestData {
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
            pre_script: String::new(),
            post_script: String::new(),
            proto: ReqProto::Http,
            grpc_proto: String::new(),
            grpc_method: String::new(),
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
    pub cert: String,
    pub key: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspace {
    #[serde(default)]
    pub ca_cert: String,
    #[serde(default)]
    pub client_certs: Vec<ClientCert>,
    #[serde(default)]
    pub mock_routes: Vec<MockRoute>,
    pub id: String,
    pub name: String,
    pub description: String,
    pub items: Vec<Item>,
    pub base_env: String,
    pub environments: Vec<Environment>,
    pub active_env: Option<String>,
    pub active_request: Option<String>,
    pub updated: u64,
}

impl Workspace {
    pub fn new(name: &str) -> Self {
        Workspace {
            ca_cert: String::new(),
            client_certs: vec![],
            mock_routes: vec![],
            id: new_id("wrk"),
            name: name.into(),
            description: String::new(),
            items: vec![],
            base_env: "{\n  \n}".into(),
            environments: vec![],
            active_env: None,
            active_request: None,
            updated: now_secs(),
        }
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Items in display order (depth-first), skipping collapsed folders' children.
    /// Returns (item index, depth).
    pub fn visible(&self, filter: &str) -> Vec<(usize, usize)> {
        let mut out = vec![];
        let f = filter.trim().to_lowercase();
        self.walk(None, 0, &f, &mut out);
        out
    }

    fn walk(&self, parent: Option<&str>, depth: usize, filter: &str, out: &mut Vec<(usize, usize)>) {
        for (i, it) in self.items.iter().enumerate() {
            if it.parent.as_deref() != parent {
                continue;
            }
            if filter.is_empty() {
                out.push((i, depth));
                if it.is_folder() && it.expanded {
                    self.walk(Some(&it.id), depth + 1, filter, out);
                }
            } else if self.matches(it, filter) {
                out.push((i, depth));
                if it.is_folder() {
                    self.walk(Some(&it.id), depth + 1, filter, out);
                }
            }
        }
    }

    fn matches(&self, it: &Item, filter: &str) -> bool {
        if it.name.to_lowercase().contains(filter) {
            return true;
        }
        if let Some(r) = it.req()
            && (r.url.to_lowercase().contains(filter) || r.method.to_lowercase().contains(filter))
        {
            return true;
        }
        if it.is_folder() {
            return self
                .items
                .iter()
                .any(|c| c.parent.as_deref() == Some(&it.id) && self.matches(c, filter));
        }
        false
    }

    pub fn remove_item(&mut self, id: &str) {
        let children: Vec<String> = self
            .items
            .iter()
            .filter(|i| i.parent.as_deref() == Some(id))
            .map(|i| i.id.clone())
            .collect();
        for c in children {
            self.remove_item(&c);
        }
        self.items.retain(|i| i.id != id);
        if self.active_request.as_deref() == Some(id) {
            self.active_request = None;
        }
    }

    pub fn duplicate_item(&mut self, id: &str, new_parent: Option<Option<String>>) -> Option<String> {
        let src = self.item(id)?.clone();
        let mut copy = src.clone();
        copy.id = new_id(if src.is_folder() { "fld" } else { "req" });
        let top = new_parent.is_none();
        if top {
            copy.name = format!("{} (Copy)", src.name);
        }
        if let Some(p) = new_parent {
            copy.parent = p;
        }
        if let Some(r) = copy.req_mut() {
            for p in r
                .params
                .iter_mut()
                .chain(r.headers.iter_mut())
                .chain(r.body_form.iter_mut())
            {
                p.id = new_id("pair");
            }
        }
        let new_id_s = copy.id.clone();
        let pos = self
            .items
            .iter()
            .position(|i| i.id == id)
            .map(|p| p + 1)
            .unwrap_or(self.items.len());
        if top {
            self.items.insert(pos, copy);
        } else {
            self.items.push(copy);
        }
        if src.is_folder() {
            let kids: Vec<String> = self
                .items
                .iter()
                .filter(|i| i.parent.as_deref() == Some(id))
                .map(|i| i.id.clone())
                .collect();
            for k in kids {
                self.duplicate_item(&k, Some(Some(new_id_s.clone())));
            }
        }
        Some(new_id_s)
    }

    /// Whether `maybe_child` is `ancestor` or lives under it.
    pub fn is_descendant(&self, maybe_child: &str, ancestor: &str) -> bool {
        let mut cur = Some(maybe_child.to_string());
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.item(&c).and_then(|i| i.parent.clone());
        }
        false
    }

    /// Move `id` to be placed before `before` (or at the end of `parent` when None).
    pub fn move_item(&mut self, id: &str, parent: Option<String>, before: Option<&str>) {
        if let Some(p) = &parent
            && self.is_descendant(p, id)
        {
            return;
        }
        let Some(pos) = self.items.iter().position(|i| i.id == id) else {
            return;
        };
        let mut it = self.items.remove(pos);
        it.parent = parent;
        let at = before
            .and_then(|b| self.items.iter().position(|i| i.id == b))
            .unwrap_or(self.items.len());
        self.items.insert(at, it);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cookie {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub git_dir: String,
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
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            git_dir: String::new(),
            mock_port: 4010,
            theme: String::new(),
            auto_theme: false,
            light_theme: "studio-light".into(),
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
            user_agent: format!("insomnia-rs/{}", env!("CARGO_PKG_VERSION")),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Data {
    pub workspaces: Vec<Workspace>,
    pub settings: Settings,
    pub cookies: Vec<Cookie>,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The app's own directory (data file, crash logs). Created on first use.
pub fn app_dir() -> PathBuf {
    // Tests must never touch the real configuration: each test process gets its own directory.
    #[cfg(test)]
    let mut p = std::env::temp_dir().join(format!("insomnia-rs-test-{}", std::process::id()));
    #[cfg(not(test))]
    let mut p = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push("insomnia-rs");
    let _ = std::fs::create_dir_all(&p);
    p
}

fn data_path() -> PathBuf {
    app_dir().join("data.json")
}

/// Outcome of reading `data.json`.
#[derive(Debug)]
pub enum LoadResult {
    /// No data file yet: start empty.
    Missing,
    Loaded(Box<Data>),
    /// The file exists but cannot be used. It was moved to `backup` (when the move worked) so nothing is lost,
    /// and the app starts empty.
    Corrupt {
        backup: Option<PathBuf>,
        error: String,
    },
}

/// Version of the on-disk layout. Bump it with a migration step in [`migrate`] whenever the shape changes.
/// Files without a `format_version` field are version 0 (everything written before versioning).
pub const FORMAT_VERSION: u32 = 1;

/// How many rotated backups of `data.json` are kept (`data.json.bak1` is the newest).
pub const BACKUPS_KEPT: u32 = 3;

/// A backup is refreshed at most this often, so frequent saves do not copy the file on every keystroke.
pub const BACKUP_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// On-disk wrapper: the data's fields with a `format_version` next to them.
#[derive(Serialize)]
struct Envelope<'a> {
    format_version: u32,
    #[serde(flatten)]
    data: &'a Data,
}

/// Bring a parsed file up to [`FORMAT_VERSION`]. Each future layout change adds a step here, keyed on `from`.
/// Version 0 -> 1 only introduced the field; the layout did not change.
fn migrate(mut v: serde_json::Value, _from: u32) -> serde_json::Value {
    if let Some(obj) = v.as_object_mut() {
        obj.insert("format_version".into(), FORMAT_VERSION.into());
    }
    v
}

/// Parse and migrate the text of a data file.
fn decode(text: &str) -> Result<Data, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let version = v.get("format_version").and_then(serde_json::Value::as_u64).unwrap_or(0);
    if version > u64::from(FORMAT_VERSION) {
        return Err(format!(
            "written by a newer version (format {version}; this build reads up to {FORMAT_VERSION})"
        ));
    }
    let v = migrate(v, u32::try_from(version).unwrap_or(FORMAT_VERSION));
    serde_json::from_value(v).map_err(|e| e.to_string())
}

/// Read a data file. A file that cannot be parsed, or that a newer build wrote, is renamed aside
/// (`data.json.corrupt-<unix time>`) rather than being overwritten by the next save.
pub fn load_from(path: &std::path::Path) -> LoadResult {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LoadResult::Missing,
        Err(e) => {
            return LoadResult::Corrupt {
                backup: None,
                error: format!("cannot read: {e}"),
            };
        }
    };
    match decode(&text) {
        Ok(d) => LoadResult::Loaded(Box::new(d)),
        Err(error) => {
            let name = format!("data.json.corrupt-{}", now_secs());
            let backup = path.with_file_name(name);
            let backup = std::fs::rename(path, &backup).ok().map(|()| backup);
            LoadResult::Corrupt { backup, error }
        }
    }
}

/// Shift the rotated backups along (`bak1` -> `bak2` -> `bak3`) and copy the current file to `bak1`.
/// Does nothing when `bak1` is newer than `interval`, or when there is no current file.
pub fn rotate_backups(path: &std::path::Path, interval: std::time::Duration) {
    if !path.exists() {
        return;
    }
    let bak = |n: u32| path.with_file_name(format!("data.json.bak{n}"));
    let newest_age = std::fs::metadata(bak(1))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if newest_age.is_some_and(|age| age < interval) {
        return;
    }
    for n in (1..BACKUPS_KEPT).rev() {
        let _ = std::fs::rename(bak(n), bak(n + 1));
    }
    let _ = std::fs::copy(path, bak(1));
}

/// Write `bytes` to `path` atomically: write a temporary file, flush it to disk, then rename it over the target.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

impl Data {
    /// Load the app's data file. Returns the data and a message for the user when the file was corrupt.
    pub fn load() -> (Data, Option<String>) {
        match load_from(&data_path()) {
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
        if std::env::var_os("INSOMNIA_SHOT").is_some() {
            return;
        }
        self.save_to(&data_path());
    }

    /// Write the data to `path`, keeping rotated backups of the previous file.
    pub fn save_to(&self, path: &std::path::Path) {
        rotate_backups(path, BACKUP_INTERVAL);
        if let Ok(s) = serde_json::to_string_pretty(&Envelope {
            format_version: FORMAT_VERSION,
            data: self,
        }) {
            let _ = write_atomic(path, s.as_bytes());
        }
    }
}

fn lookup(v: &serde_json::Value, path: &str) -> Option<String> {
    let mut cur = v;
    for part in path.split('.') {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        cur = match cur {
            serde_json::Value::Object(m) => m.get(part)?,
            serde_json::Value::Array(a) => a.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(match cur {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    })
}

/// Merge base environment with the sub environment (sub wins, shallow merge like Insomnia).
pub fn merged_env(base: &str, sub: Option<&str>) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for src in [Some(base), sub].into_iter().flatten() {
        if let Ok(serde_json::Value::Object(m)) = serde_json::from_str::<serde_json::Value>(src) {
            for (k, v) in m {
                out.insert(k, v);
            }
        }
    }
    serde_json::Value::Object(out)
}

/// Replace `{{ _.name }}`, `{{ name }}` and a small set of `{% tag %}`s.
pub fn interpolate(input: &str, env: &serde_json::Value) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    loop {
        let var = rest.find("{{");
        let tag = rest.find("{%");
        let (start, is_tag) = match (var, tag) {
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
        let close = if is_tag { "%}" } else { "}}" };
        let Some(end_rel) = rest[start + 2..].find(close) else {
            break;
        };
        let inner = rest[start + 2..start + 2 + end_rel].trim();
        out.push_str(&rest[..start]);
        let replacement = if is_tag { eval_tag(inner) } else { eval_var(inner, env) };
        match replacement {
            Some(r) => out.push_str(&r),
            None => out.push_str(&rest[start..start + 2 + end_rel + 2]),
        }
        rest = &rest[start + 2 + end_rel + 2..];
    }
    out.push_str(rest);
    out
}

fn eval_var(inner: &str, env: &serde_json::Value) -> Option<String> {
    let path = inner.strip_prefix("_.").unwrap_or(inner);
    lookup(env, path)
}

fn eval_tag(inner: &str) -> Option<String> {
    let name = inner.split_whitespace().next()?;
    match name {
        "uuid" => Some(uuid::Uuid::new_v4().to_string()),
        "now" => {
            let secs = now_secs();
            if inner.contains("millis") {
                Some(format!("{}", secs * 1000))
            } else if inner.contains("unix") {
                Some(secs.to_string())
            } else {
                Some(iso8601(secs))
            }
        }
        "timestamp" => Some(now_secs().to_string()),
        _ => None,
    }
}

pub fn iso8601(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mth <= 2 { y + 1 } else { y };
    format!("{y:04}-{mth:02}-{d:02}T{h:02}:{m:02}:{s:02}.000Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates() {
        let env = merged_env(r#"{"host":"a.com","n":{"x":1}}"#, Some(r#"{"host":"b.com"}"#));
        assert_eq!(
            interpolate("https://{{ _.host }}/{{n.x}}/{{ missing }}", &env),
            "https://b.com/1/{{ missing }}"
        );
    }

    #[test]
    fn iso() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso8601(1_700_000_000), "2023-11-14T22:13:20.000Z");
    }
}

/// Names of `:name` path segments in the path portion of a URL.
pub fn path_param_names(url: &str) -> Vec<String> {
    let after_scheme = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let path = match after_scheme.find('/') {
        Some(i) => &after_scheme[i..],
        None => return vec![],
    };
    let path = path.split(['?', '#']).next().unwrap_or("");
    let mut out: Vec<String> = vec![];
    for seg in path.split('/') {
        if let Some(n) = seg.strip_prefix(':')
            && !n.is_empty()
            && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            && !out.iter().any(|i| i == n)
        {
            out.push(n.to_string());
        }
    }
    out
}

#[cfg(test)]
mod path_tests {
    use super::*;
    #[test]
    fn finds_path_params() {
        assert_eq!(
            path_param_names("https://a.b/users/:id/posts/:post_id?x=:no"),
            vec!["id", "post_id"]
        );
        assert!(path_param_names("http://localhost:8080").is_empty());
    }
}

#[cfg(test)]
mod tree_tests {
    use super::*;

    fn folder(ws: &mut Workspace, id: &str, parent: Option<&str>) {
        ws.items.push(Item {
            id: id.into(),
            parent: parent.map(String::from),
            name: format!("folder {id}"),
            expanded: true,
            kind: ItemKind::Folder,
        });
    }

    fn request(ws: &mut Workspace, id: &str, parent: Option<&str>, url: &str) {
        ws.items.push(Item {
            id: id.into(),
            parent: parent.map(String::from),
            name: format!("request {id}"),
            expanded: false,
            kind: ItemKind::Request(Box::new(RequestData {
                url: url.into(),
                method: "GET".into(),
                params: vec![Pair::new("q", "1")],
                ..Default::default()
            })),
        });
    }

    fn sample() -> Workspace {
        let mut ws = Workspace::new("t");
        folder(&mut ws, "f1", None);
        request(&mut ws, "r1", Some("f1"), "https://x/a");
        folder(&mut ws, "f2", Some("f1"));
        request(&mut ws, "r2", Some("f2"), "https://x/b");
        request(&mut ws, "r3", None, "https://x/c");
        ws
    }

    #[test]
    fn visible_lists_depth_first_and_respects_collapsed_folders() {
        let mut ws = sample();
        let ids = |v: Vec<(usize, usize)>, ws: &Workspace| -> Vec<(String, usize)> {
            v.into_iter().map(|(i, d)| (ws.items[i].id.clone(), d)).collect()
        };
        let all = ids(ws.visible(""), &ws);
        assert_eq!(
            all,
            vec![
                ("f1".into(), 0),
                ("r1".into(), 1),
                ("f2".into(), 1),
                ("r2".into(), 2),
                ("r3".into(), 0)
            ]
        );
        ws.item_mut("f1").unwrap().expanded = false;
        assert_eq!(ids(ws.visible(""), &ws).len(), 2);
    }

    #[test]
    fn filter_keeps_ancestors_of_matches_and_is_case_insensitive() {
        let ws = sample();
        let names: Vec<String> = ws
            .visible("  R2 ")
            .iter()
            .map(|(i, _)| ws.items[*i].id.clone())
            .collect();
        assert_eq!(names, vec!["f1", "f2", "r2"]);
        assert!(ws.visible("nothing-matches").is_empty());
        // matches on method and URL too
        assert!(!ws.visible("get").is_empty());
        assert!(!ws.visible("https://x/c").is_empty());
    }

    #[test]
    fn remove_item_removes_descendants_and_clears_active_request() {
        let mut ws = sample();
        ws.active_request = Some("r2".into());
        ws.remove_item("f1");
        let ids: Vec<&str> = ws.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["r3"]);
        assert_eq!(ws.active_request, None);
    }

    #[test]
    fn duplicate_top_level_inserts_after_source_with_new_pair_ids() {
        let mut ws = sample();
        let new = ws.duplicate_item("r3", None).expect("copy");
        let pos = ws.items.iter().position(|i| i.id == new).unwrap();
        assert_eq!(ws.items[pos - 1].id, "r3");
        assert_eq!(ws.items[pos].name, "request r3 (Copy)");
        let (orig, copy) = (
            ws.item("r3").unwrap().req().unwrap(),
            ws.item(&new).unwrap().req().unwrap(),
        );
        assert_ne!(orig.params[0].id, copy.params[0].id);
    }

    #[test]
    fn duplicate_folder_copies_children_under_the_new_folder() {
        let mut ws = sample();
        let new = ws.duplicate_item("f1", None).expect("copy");
        let children: Vec<&Item> = ws
            .items
            .iter()
            .filter(|i| i.parent.as_deref() == Some(new.as_str()))
            .collect();
        assert_eq!(children.len(), 2, "r1 and f2 are copied under the new folder");
        let grandchildren = ws
            .items
            .iter()
            .filter(|i| children.iter().any(|c| i.parent.as_deref() == Some(c.id.as_str())))
            .count();
        assert_eq!(grandchildren, 1, "r2 is copied under the copied f2");
    }

    #[test]
    fn duplicate_missing_item_returns_none() {
        let mut ws = sample();
        assert!(ws.duplicate_item("nope", None).is_none());
    }

    #[test]
    fn descendant_check_walks_up_the_tree() {
        let ws = sample();
        assert!(ws.is_descendant("r2", "f1"));
        assert!(ws.is_descendant("f1", "f1"));
        assert!(!ws.is_descendant("r3", "f1"));
        assert!(!ws.is_descendant("missing", "f1"));
    }

    #[test]
    fn move_into_own_descendant_is_refused() {
        let mut ws = sample();
        ws.move_item("f1", Some("f2".into()), None);
        assert_eq!(ws.item("f1").unwrap().parent, None);
    }

    #[test]
    fn move_reorders_and_reparents() {
        let mut ws = sample();
        ws.move_item("r3", Some("f2".into()), Some("r2"));
        assert_eq!(ws.item("r3").unwrap().parent.as_deref(), Some("f2"));
        let order: Vec<&str> = ws.items.iter().map(|i| i.id.as_str()).collect();
        let r3 = order.iter().position(|x| *x == "r3").unwrap();
        let r2 = order.iter().position(|x| *x == "r2").unwrap();
        assert!(r3 < r2);
        // moving an unknown item or before an unknown target is a no-op or appends
        ws.move_item("ghost", None, None);
        ws.move_item("r1", None, Some("ghost"));
        assert_eq!(ws.items.last().unwrap().id, "r1");
    }

    #[test]
    fn env_merge_sub_wins_and_bad_json_is_ignored() {
        let base = r#"{"a":"1","b":"2"}"#;
        let v = merged_env(base, Some(r#"{"b":"3"}"#));
        assert_eq!(v["a"], "1");
        assert_eq!(v["b"], "3");
        let v = merged_env("not json", Some(r#"[1,2]"#));
        assert_eq!(v, serde_json::json!({}));
        assert_eq!(merged_env(base, None)["b"], "2");
    }

    #[test]
    fn interpolate_handles_unterminated_and_unknown_tokens() {
        let env = merged_env(r#"{"h":"x"}"#, None);
        assert_eq!(interpolate("a {{ h", &env), "a {{ h");
        assert_eq!(interpolate("{% uuid", &env), "{% uuid");
        assert_eq!(interpolate("{% nope %}", &env), "{% nope %}");
        assert_eq!(interpolate("{{ h }}{{ h }}", &env), "xx");
        assert_eq!(interpolate("é{{ h }}ü", &env), "éxü");
    }

    #[test]
    fn interpolate_expands_builtin_tags() {
        let env = serde_json::json!({});
        let out = interpolate("{% uuid 'v4' %}", &env);
        assert_eq!(out.len(), 36);
        assert!(interpolate("{% timestamp %}", &env).parse::<u64>().is_ok());
        assert!(interpolate("{% now 'millis' %}", &env).parse::<u64>().unwrap() > 1_000_000_000_000);
        assert!(interpolate("{% now 'unix' %}", &env).parse::<u64>().is_ok());
        assert!(interpolate("{% now 'iso-8601' %}", &env).ends_with('Z'));
    }

    #[test]
    fn iso8601_matches_known_dates() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso8601(951782400), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso8601(1767225599), "2025-12-31T23:59:59.000Z");
    }
}

#[cfg(test)]
mod persistence_tests {
    use super::{LoadResult, load_from, write_atomic};
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("insomnia-rs-test-{name}-{}", super::new_id("t")));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn missing_file_is_reported_as_missing() {
        let dir = scratch("missing");
        assert!(matches!(load_from(&dir.join("data.json")), LoadResult::Missing));
    }

    #[test]
    fn valid_file_loads() {
        let dir = scratch("valid");
        let path = dir.join("data.json");
        std::fs::write(&path, serde_json::to_string(&super::Data::default()).unwrap()).unwrap();
        assert!(matches!(load_from(&path), LoadResult::Loaded(_)));
    }

    #[test]
    fn corrupt_file_is_kept_as_a_backup_not_overwritten() {
        let dir = scratch("corrupt");
        let path = dir.join("data.json");
        std::fs::write(&path, "{ this is not json").unwrap();
        match load_from(&path) {
            LoadResult::Corrupt { backup: Some(b), error } => {
                assert!(!error.is_empty());
                assert!(!path.exists(), "the damaged file must be moved away");
                assert_eq!(std::fs::read_to_string(&b).unwrap(), "{ this is not json");
                assert!(
                    b.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("data.json.corrupt-")
                );
            }
            other => panic!("expected a kept backup, got {other:?}"),
        }
    }

    #[test]
    fn unreadable_path_is_reported_without_a_backup() {
        let dir = scratch("unreadable");
        match load_from(&dir) {
            LoadResult::Corrupt { backup: None, .. } => {}
            other => panic!("expected corrupt with no backup, got {other:?}"),
        }
    }

    #[test]
    fn atomic_write_replaces_the_file_and_leaves_no_temp_file() {
        let dir = scratch("atomic");
        let path = dir.join("data.json");
        std::fs::write(&path, "old").unwrap();
        write_atomic(&path, b"new contents").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new contents");
        assert!(!path.with_extension("json.tmp").exists());
    }
}

#[cfg(test)]
mod security_default_tests {
    use super::Settings;

    #[test]
    fn tls_verification_is_on_by_default() {
        assert!(Settings::default().validate_ssl);
    }
}

#[cfg(test)]
mod versioning_tests {
    use super::{LoadResult, load_from};
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("insomnia-rs-test-{name}-{}", super::new_id("t")));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn legacy_file_without_a_version_loads_and_is_upgraded_on_save() {
        let dir = scratch("legacy");
        let path = dir.join("data.json");
        std::fs::write(&path, r#"{"workspaces":[],"settings":{},"cookies":[]}"#).ok();
        let LoadResult::Loaded(d) = load_from(&path) else {
            panic!("legacy file should load");
        };
        d.save_to(&path);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            text.contains("\"format_version\": 1"),
            "saved file records its version: {text}"
        );
    }

    #[test]
    fn file_from_a_newer_build_is_moved_aside_not_loaded() {
        let dir = scratch("newer");
        let path = dir.join("data.json");
        std::fs::write(
            &path,
            r#"{"format_version": 99, "workspaces":[],"settings":{},"cookies":[]}"#,
        )
        .ok();
        match load_from(&path) {
            LoadResult::Corrupt { backup, error } => {
                assert!(error.contains("newer version"), "{error}");
                assert!(backup.is_some_and(|b| b.exists()));
            }
            other => panic!("expected Corrupt, got {other:?}"),
        }
        assert!(!path.exists());
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = scratch("roundtrip");
        let path = dir.join("data.json");
        let mut d = super::Data::default();
        d.settings.user_agent = "roundtrip-test".into();
        d.save_to(&path);
        let LoadResult::Loaded(back) = load_from(&path) else {
            panic!("saved file should load");
        };
        assert_eq!(back.settings.user_agent, "roundtrip-test");
    }

    #[test]
    fn backups_rotate_and_keep_only_the_newest_three() {
        let dir = scratch("rotate");
        let path = dir.join("data.json");
        let zero = std::time::Duration::ZERO;
        for n in 1..=4 {
            std::fs::write(&path, format!("v{n}")).ok();
            super::rotate_backups(&path, zero);
        }
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        assert_eq!(read("data.json.bak1"), "v4");
        assert_eq!(read("data.json.bak2"), "v3");
        assert_eq!(read("data.json.bak3"), "v2");
        assert!(!dir.join("data.json.bak4").exists());
    }

    #[test]
    fn backup_is_skipped_when_recent() {
        let dir = scratch("recent");
        let path = dir.join("data.json");
        std::fs::write(&path, "a").ok();
        super::rotate_backups(&path, std::time::Duration::ZERO);
        std::fs::write(&path, "b").ok();
        super::rotate_backups(&path, std::time::Duration::from_secs(3600));
        assert!(!dir.join("data.json.bak2").exists());
        assert_eq!(
            std::fs::read_to_string(dir.join("data.json.bak1")).unwrap_or_default(),
            "a"
        );
    }
}

#[cfg(test)]
mod gap_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_body_kind_names_its_content_type_and_language() {
        let cases = [
            (BodyKind::None, None, "plaintext"),
            (BodyKind::Json, Some("application/json"), "json"),
            (BodyKind::Graphql, Some("application/json"), "json"),
            (
                BodyKind::FormUrlEncoded,
                Some("application/x-www-form-urlencoded"),
                "plaintext",
            ),
            (BodyKind::Multipart, Some("multipart/form-data"), "plaintext"),
            (BodyKind::Xml, Some("application/xml"), "html"),
            (BodyKind::Yaml, Some("application/yaml"), "yaml"),
            (BodyKind::Text, Some("text/plain"), "plaintext"),
        ];
        for (kind, content_type, language) in cases {
            assert_eq!(kind.content_type(), content_type, "{kind:?}");
            assert_eq!(kind.language(), language, "{kind:?}");
        }
    }

    #[test]
    fn variables_resolve_nested_paths_and_leave_unknown_ones_alone() {
        let env = json!({
            "a": {"b": ["x", {"c": 5}]},
            "n": null,
            "t": true,
            "s": "str"
        });
        assert_eq!(interpolate("{{ a.b.0 }}", &env), "x");
        assert_eq!(interpolate("{{ a.b.1.c }}", &env), "5");
        assert_eq!(interpolate("{{ _.s }}", &env), "str");
        assert_eq!(interpolate("{{ n }}", &env), "");
        assert_eq!(interpolate("{{ t }}", &env), "true");
        assert_eq!(interpolate("{{ a..b }}", &env), "{{ a..b }}");
        assert_eq!(interpolate("{{ a.b.x }}", &env), "{{ a.b.x }}");
        assert_eq!(interpolate("{{ a.b.9 }}", &env), "{{ a.b.9 }}");
        assert_eq!(interpolate("{{ s.q }}", &env), "{{ s.q }}");
    }

    #[test]
    fn unclosed_placeholders_are_kept_verbatim() {
        let env = json!({"s": "str"});
        assert_eq!(interpolate("abc {{ s", &env), "abc {{ s");
        assert_eq!(interpolate("abc {% timestamp", &env), "abc {% timestamp");
    }

    #[test]
    fn tags_and_variables_interleave_in_either_order() {
        let env = json!({"s": "str"});
        let out = interpolate("{% timestamp %}|{{ s }}", &env);
        let (stamp, rest) = out.split_once('|').expect("separator kept");
        assert!(stamp.parse::<u64>().is_ok(), "{stamp}");
        assert_eq!(rest, "str");
        let out = interpolate("{{ s }}|{% timestamp %}", &env);
        let (first, stamp) = out.split_once('|').expect("separator kept");
        assert_eq!(first, "str");
        assert!(stamp.parse::<u64>().is_ok(), "{stamp}");
    }

    #[test]
    fn built_in_tags_produce_their_formats() {
        let env = json!({});
        let millis = interpolate("{% now 'millis' %}", &env);
        assert!(millis.parse::<u128>().is_ok_and(|m| m > 1_000_000_000_000), "{millis}");
        let unix = interpolate("{% now 'unix' %}", &env);
        assert!(unix.parse::<u64>().is_ok_and(|s| s > 1_000_000_000), "{unix}");
        let iso = interpolate("{% now %}", &env);
        assert!(iso.contains('T') && iso.ends_with('Z'), "{iso}");
        assert_eq!(interpolate("{% uuid 'v4' %}", &env).len(), 36);
        assert_eq!(interpolate("{% nope %}", &env), "{% nope %}");
        assert_eq!(interpolate("{%  %}", &env), "{%  %}");
    }

    #[test]
    fn merged_env_ignores_unparsable_sources() {
        let merged = merged_env("not json", Some("{\"k\":1}"));
        assert_eq!(merged, json!({"k": 1}));
        let merged = merged_env("[1,2]", None);
        assert_eq!(merged, json!({}));
    }
}
