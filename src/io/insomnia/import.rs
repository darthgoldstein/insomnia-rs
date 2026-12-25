//! Reads an Insomnia v4 export, or a bare curl command, into workspaces.

use super::*;

/// Import an Insomnia v4 export (or a bare curl command). Returns new workspaces.
pub fn import(text: &str) -> Result<Vec<Workspace>, String> {
    import_with(text, true)
}

/// An Insomnia export with the ids it was written with, as Git Sync needs to compare two versions of one
/// collection and keep open tabs pointing at the same requests. Anything that is not an Insomnia export is
/// imported as [`import_any`] would.
pub fn import_exact(text: &str) -> Result<Vec<Workspace>, String> {
    let v = parse_any(text.trim())?;
    if v.get("resources").is_some() && v.get("__export_format").and_then(Value::as_u64).unwrap_or(4) >= 3 {
        return import_value(&v, false);
    }
    import_any(text)
}

fn import_with(text: &str, fresh: bool) -> Result<Vec<Workspace>, String> {
    let text = text.trim();
    if text.starts_with("curl") {
        return import_curl(text);
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Not valid JSON: {e}"))?;
    import_value(&v, fresh)
}

/// An Insomnia export already parsed, so a caller that has the parsed value does not parse the text again.
/// `fresh` gives every item a new id.
pub(crate) fn import_value(v: &Value, fresh: bool) -> Result<Vec<Workspace>, String> {
    let resources = v
        .get("resources")
        .and_then(|r| r.as_array())
        .ok_or("No `resources` array found; is this an Insomnia export?")?;

    let mut workspaces: Vec<Workspace> = vec![];
    for r in resources.iter().filter(|r| s(r, "_type") == "workspace") {
        let mut w = if s(r, "scope") == "mock-server" {
            Workspace::new_mock(&s(r, "name"))
        } else {
            Workspace::new(&s(r, "name"))
        };
        w.id = s(r, "_id");
        w.description = s(r, "description");
        workspaces.push(w);
    }
    if workspaces.is_empty() {
        return Err("Export contains no workspace".into());
    }

    let ws_ids: Vec<String> = workspaces.iter().map(|w| w.id.clone()).collect();
    // Each resource's parent and type by id, looked up once: walking the list for every item made a large
    // export take time that grew with the square of its size.
    let by_id: std::collections::HashMap<String, (String, String)> = resources
        .iter()
        .map(|r| (s(r, "_id"), (s(r, "parentId"), s(r, "_type"))))
        .collect();
    let root_of = |mut pid: String| -> Option<usize> {
        for _ in 0..64 {
            if let Some(i) = ws_ids.iter().position(|w| *w == pid) {
                return Some(i);
            }
            pid = by_id.get(&pid).map(|(parent, _)| parent.clone())?;
        }
        None
    };

    let mut folder_envs: Vec<(usize, String, String)> = vec![];
    for r in resources {
        let ty = s(r, "_type");
        let pid = s(r, "parentId");
        let Some(wi) = root_of(pid.clone()) else { continue };
        let is_ws_parent = workspaces[wi].id == pid;
        let parent = if is_ws_parent { None } else { Some(pid.clone()) };
        match ty.as_str() {
            "request_group" => {
                let id = s(r, "_id");
                let mut f = FolderSettings {
                    headers: pairs(r, "headers"),
                    pre_script: s(r, "preRequestScript"),
                    post_script: s(r, "afterResponseScript"),
                    ..Default::default()
                };
                if let Some(a) = r.get("authentication") {
                    let mut tmp = RequestData::default();
                    apply_auth(&mut tmp, a);
                    f.auth = tmp.auth;
                }
                if !f.is_empty() {
                    workspaces[wi].folders.insert(id.clone(), f);
                }
                workspaces[wi].items.push(Item {
                    id,
                    parent,
                    name: s(r, "name"),
                    expanded: true,
                    kind: ItemKind::Folder,
                });
            }
            "websocket_request" | "grpc_request" => {
                let rd = realtime_request(r, &ty);
                workspaces[wi].items.push(Item {
                    id: s(r, "_id"),
                    parent,
                    name: s(r, "name"),
                    expanded: true,
                    kind: ItemKind::Request(Box::new(rd)),
                });
            }
            "request" => {
                let rd = http_request(r);
                workspaces[wi].items.push(Item {
                    id: s(r, "_id"),
                    parent,
                    name: s(r, "name"),
                    expanded: true,
                    kind: ItemKind::Request(Box::new(rd)),
                });
            }
            "environment" => {
                let data = r
                    .get("data")
                    .map(|d| serde_json::to_string_pretty(d).unwrap_or_default())
                    .unwrap_or_else(|| "{}".into());
                let parent_is_folder = by_id.get(&pid).is_some_and(|(_, ty)| ty == "request_group");
                if is_ws_parent || s(r, "name") == "Base Environment" {
                    workspaces[wi].base_env = data;
                } else if parent_is_folder {
                    folder_envs.push((wi, pid.clone(), data));
                } else {
                    workspaces[wi].environments.push(Environment {
                        id: s(r, "_id"),
                        name: s(r, "name"),
                        data,
                        color: 0x7d69cb,
                        private: r.get("isPrivate").and_then(Value::as_bool).unwrap_or(false),
                        // Nested under another sub-environment; checked against the imported set below.
                        parent: Some(pid.clone()),
                    });
                }
            }
            "mock_route" => {
                let path = s(r, "name");
                workspaces[wi].mock_routes.push(MockRoute {
                    id: s(r, "_id"),
                    method: if s(r, "method").is_empty() {
                        "GET".into()
                    } else {
                        s(r, "method").to_uppercase()
                    },
                    path: if path.starts_with('/') {
                        path
                    } else {
                        format!("/{path}")
                    },
                    status: r
                        .get("statusCode")
                        .and_then(Value::as_u64)
                        .and_then(|n| u16::try_from(n).ok())
                        .unwrap_or(200),
                    body: s(r, "body"),
                    content_type: s(r, "mimeType"),
                    enabled: !r.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                });
            }
            "client_certificate" => {
                // Insomnia keeps a bundle in `pfx` and PEM files in `cert` and `key`.
                let pfx = s(r, "pfx");
                let (cert, key) = if pfx.is_empty() {
                    (s(r, "cert"), s(r, "key"))
                } else {
                    (pfx, String::new())
                };
                workspaces[wi].client_certs.push(ClientCert {
                    id: s(r, "_id"),
                    host: s(r, "host"),
                    cert,
                    key,
                    passphrase: s(r, "passphrase"),
                    enabled: !r.get("disabled").and_then(Value::as_bool).unwrap_or(false),
                });
            }
            _ => {}
        }
    }
    // A folder's environment belongs to that folder; a sub-environment's parent must be another imported
    // environment, otherwise it sits directly under the base environment.
    for (wi, folder, data) in folder_envs {
        workspaces[wi].folders.entry(folder).or_default().environment = data;
    }
    for w in &mut workspaces {
        drop_unknown_env_parents(w);
        if fresh {
            give_fresh_ids(w);
        }
    }
    Ok(workspaces)
}

/// A bare curl command becomes one workspace with one request.
fn import_curl(text: &str) -> Result<Vec<Workspace>, String> {
    let r = crate::http::from_curl(text).ok_or("Could not parse curl command")?;
    let mut w = Workspace::new("Imported from curl");
    let name = if r.url.is_empty() {
        "curl request".to_string()
    } else {
        r.url.clone()
    };
    w.items.push(Item {
        id: new_id("req"),
        parent: None,
        name,
        expanded: true,
        kind: ItemKind::Request(Box::new(r)),
    });
    Ok(vec![w])
}

/// A `websocket_request` or `grpc_request` resource.
fn realtime_request(r: &Value, ty: &str) -> RequestData {
    let mut rd = RequestData::default();
    rd.url = s(r, "url");
    rd.description = s(r, "description");
    if ty == "websocket_request" {
        rd.proto = ReqProto::Ws;
        rd.headers = pairs(r, "headers");
        rd.body_text = s(r, "message");
    } else {
        rd.proto = ReqProto::Grpc;
        rd.headers = pairs(r, "metadata");
        rd.body_text = r.get("body").map(|b| s(b, "text")).unwrap_or_default();
        rd.grpc_proto = s(r, "protoFilePath");
        rd.grpc_includes = s(r, "protoIncludePaths");
        rd.grpc_reflect = r.get("serverReflection").and_then(Value::as_bool).unwrap_or(false);
        rd.grpc_method = s(r, "protoMethodName");
    }
    rd
}

/// An HTTP `request` resource: method, URL, scripts, params, headers, per-request settings, body and auth.
fn http_request(r: &Value) -> RequestData {
    let mut rd = RequestData::default();
    rd.method = if s(r, "method").is_empty() {
        "GET".into()
    } else {
        s(r, "method")
    };
    rd.url = s(r, "url");
    rd.description = s(r, "description");
    rd.pre_script = s(r, "preRequestScript");
    rd.post_script = s(r, "afterResponseScript");
    rd.params = pairs(r, "parameters");
    rd.path_params = pairs(r, "pathParameters");
    rd.headers = pairs(r, "headers");
    rd.follow_redirects = s(r, "settingFollowRedirects") != "off";
    rd.send_cookies = r.get("settingSendCookies").and_then(|v| v.as_bool()).unwrap_or(true);
    rd.store_cookies = r.get("settingStoreCookies").and_then(|v| v.as_bool()).unwrap_or(true);
    rd.proxy = r.get("settingProxy").and_then(Value::as_str).map(str::to_string);
    if let Some(b) = r.get("body") {
        apply_body(&mut rd, b);
    }
    if let Some(a) = r.get("authentication") {
        apply_auth(&mut rd, a);
    }
    rd
}

/// Set a request's body from an Insomnia `body` object, choosing the body kind from its MIME type.
fn apply_body(rd: &mut RequestData, b: &Value) {
    let mime = s(b, "mimeType");
    let text = s(b, "text");
    if mime.contains("json") {
        rd.body_kind = BodyKind::Json;
        rd.body_text = text;
    } else if mime.contains("graphql") {
        rd.body_kind = BodyKind::Graphql;
        if let Ok(g) = serde_json::from_str::<Value>(&text) {
            rd.body_text = s(&g, "query");
            rd.body_vars = g
                .get("variables")
                .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
                .unwrap_or_default();
        } else {
            rd.body_text = text;
        }
    } else if mime.contains("x-www-form-urlencoded") {
        rd.body_kind = BodyKind::FormUrlEncoded;
        rd.body_form = pairs(b, "params");
    } else if mime.contains("multipart") {
        rd.body_kind = BodyKind::Multipart;
        rd.body_form = pairs(b, "params");
    } else if mime.contains("xml") {
        rd.body_kind = BodyKind::Xml;
        rd.body_text = text;
    } else if mime.contains("yaml") {
        rd.body_kind = BodyKind::Yaml;
        rd.body_text = text;
    } else if !mime.is_empty() || !text.is_empty() {
        rd.body_kind = BodyKind::Text;
        rd.body_text = text;
    }
}

/// A sub-environment whose parent was not imported sits directly under the base environment.
fn drop_unknown_env_parents(w: &mut Workspace) {
    let ids: std::collections::HashSet<String> = w.environments.iter().map(|e| e.id.clone()).collect();
    for e in &mut w.environments {
        if e.parent.as_ref().is_some_and(|p| !ids.contains(p)) {
            e.parent = None;
        }
    }
}

/// Fresh ids avoid collisions with already-imported copies. Folder settings follow their folders to the new ids.
fn give_fresh_ids(w: &mut Workspace) {
    let mut map = std::collections::HashMap::new();
    for it in &w.items {
        map.insert(it.id.clone(), new_id(if it.is_folder() { "fld" } else { "req" }));
    }
    for it in &mut w.items {
        it.id = map[&it.id].clone();
        if let Some(p) = &it.parent {
            it.parent = map.get(p).cloned();
        }
    }
    w.folders = std::mem::take(&mut w.folders)
        .into_iter()
        .filter_map(|(old_id, settings)| map.get(&old_id).map(|new_id| (new_id.clone(), settings)))
        .collect();
    w.id = new_id("wrk");
}

/// Set a request's auth from an Insomnia `authentication` object. Unknown types leave the auth as it is.
fn apply_auth(rd: &mut RequestData, a: &Value) {
    let off = a.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false);
    match s(a, "type").as_str() {
        "basic" => {
            rd.auth = Auth {
                kind: AuthKind::Basic,
                a: s(a, "username"),
                b: s(a, "password"),
                c: "Bearer".into(),
                disabled: off,
                ..Default::default()
            }
        }
        "oauth2" => {
            rd.auth = Auth {
                kind: AuthKind::OAuth2,
                a: s(a, "accessTokenUrl"),
                b: s(a, "clientId"),
                c: s(a, "clientSecret"),
                d: s(a, "scope"),
                e: s(a, "username"),
                f: s(a, "password"),
                g: if s(a, "grantType").is_empty() {
                    "client_credentials".into()
                } else {
                    s(a, "grantType")
                },
                disabled: off,
            }
        }
        "digest" => {
            rd.auth = Auth {
                kind: AuthKind::Digest,
                a: s(a, "username"),
                b: s(a, "password"),
                c: "Bearer".into(),
                disabled: off,
                ..Default::default()
            }
        }
        "bearer" => {
            rd.auth = Auth {
                kind: AuthKind::Bearer,
                b: s(a, "token"),
                c: if s(a, "prefix").is_empty() {
                    "Bearer".into()
                } else {
                    s(a, "prefix")
                },
                disabled: off,
                ..Default::default()
            }
        }
        "apikey" => {
            rd.auth = Auth {
                kind: AuthKind::ApiKey,
                a: s(a, "key"),
                b: s(a, "value"),
                c: if s(a, "addTo") == "queryParams" {
                    "query".into()
                } else {
                    "header".into()
                },
                disabled: off,
                ..Default::default()
            }
        }
        "inherit" => {
            rd.auth = Auth {
                kind: AuthKind::Inherit,
                ..Default::default()
            }
        }
        _ => {}
    }
}
