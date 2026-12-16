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
        Pair { id: new_id("pair"), name: name.into(), value: value.into(), enabled: true, description: String::new() }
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
    pub fn short(self) -> &'static str {
        match self {
            BodyKind::None => "Body",
            BodyKind::Json => "JSON",
            BodyKind::FormUrlEncoded => "Form",
            BodyKind::Multipart => "Multipart",
            BodyKind::Graphql => "GraphQL",
            BodyKind::Xml => "XML",
            BodyKind::Yaml => "YAML",
            BodyKind::Text => "Text",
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
    pub const ALL: [AuthKind; 6] = [AuthKind::None, AuthKind::Basic, AuthKind::Digest, AuthKind::Bearer, AuthKind::OAuth2, AuthKind::ApiKey];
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
    pub fn short(self) -> &'static str {
        match self {
            AuthKind::None => "Auth",
            AuthKind::Basic => "Basic",
            AuthKind::Bearer => "Bearer",
            AuthKind::ApiKey => "API Key",
            AuthKind::Digest => "Digest",
            AuthKind::OAuth2 => "OAuth 2",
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
            auth: Auth { c: "Bearer".into(), ..Default::default() },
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
        if let Some(r) = it.req() {
            if r.url.to_lowercase().contains(filter) || r.method.to_lowercase().contains(filter) {
                return true;
            }
        }
        if it.is_folder() {
            return self.items.iter().any(|c| c.parent.as_deref() == Some(&it.id) && self.matches(c, filter));
        }
        false
    }

    pub fn remove_item(&mut self, id: &str) {
        let children: Vec<String> =
            self.items.iter().filter(|i| i.parent.as_deref() == Some(id)).map(|i| i.id.clone()).collect();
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
            for p in r.params.iter_mut().chain(r.headers.iter_mut()).chain(r.body_form.iter_mut()) {
                p.id = new_id("pair");
            }
        }
        let new_id_s = copy.id.clone();
        // insert right after the source for top-level duplication
        let pos = self.items.iter().position(|i| i.id == id).map(|p| p + 1).unwrap_or(self.items.len());
        if top {
            self.items.insert(pos, copy);
        } else {
            self.items.push(copy);
        }
        if src.is_folder() {
            let kids: Vec<String> =
                self.items.iter().filter(|i| i.parent.as_deref() == Some(id)).map(|i| i.id.clone()).collect();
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
        if let Some(p) = &parent {
            if self.is_descendant(p, id) {
                return;
            }
        }
        let Some(pos) = self.items.iter().position(|i| i.id == id) else { return };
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

fn data_path() -> PathBuf {
    let mut p = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    p.push("insomnia-rs");
    let _ = std::fs::create_dir_all(&p);
    p.push("data.json");
    p
}

impl Data {
    pub fn load() -> Data {
        match std::fs::read_to_string(data_path()) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Data::default(),
        }
    }

    pub fn save(&self) {
        // the offscreen screenshot hook must never touch the user's real data
        if std::env::var_os("INSOMNIA_SHOT").is_some() {
            return;
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let path = data_path();
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Environment variable interpolation
// ---------------------------------------------------------------------------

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
        let Some(end_rel) = rest[start + 2..].find(close) else { break };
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
        assert_eq!(interpolate("https://{{ _.host }}/{{n.x}}/{{ missing }}", &env), "https://b.com/1/{{ missing }}");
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
        if let Some(n) = seg.strip_prefix(':') {
            if !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') && !out.contains(&n.to_string()) {
                out.push(n.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod path_tests {
    use super::*;
    #[test]
    fn finds_path_params() {
        assert_eq!(path_param_names("https://a.b/users/:id/posts/:post_id?x=:no"), vec!["id", "post_id"]);
        assert!(path_param_names("http://localhost:8080").is_empty());
    }
}
