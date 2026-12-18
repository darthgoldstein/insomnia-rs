// Importers build a request up field by field as they meet each key; struct-init syntax would obscure that.
#![allow(clippy::field_reassign_with_default)]
//! Import / export in the Insomnia v4 export format (plus raw curl import).

use crate::model::*;
use serde_json::{Value, json};

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn pairs(v: &Value, k: &str) -> Vec<Pair> {
    v.get(k)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|p| Pair {
                    id: new_id("pair"),
                    name: s(p, "name"),
                    value: s(p, "value"),
                    enabled: !p.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false),
                    description: s(p, "description"),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn export_workspace(w: &Workspace) -> String {
    let mut res: Vec<Value> = vec![];
    res.push(json!({"_id": w.id, "_type": "workspace", "parentId": null, "name": w.name, "description": w.description, "scope": "collection"}));
    let base_id = format!("env_base_{}", w.id);
    res.push(json!({
        "_id": base_id, "_type": "environment", "parentId": w.id, "name": "Base Environment",
        "data": serde_json::from_str::<Value>(&w.base_env).unwrap_or(json!({})),
    }));
    for e in &w.environments {
        res.push(json!({
            "_id": e.id, "_type": "environment", "parentId": base_id, "name": e.name,
            "data": serde_json::from_str::<Value>(&e.data).unwrap_or(json!({})),
        }));
    }
    for it in &w.items {
        let parent = it.parent.clone().unwrap_or_else(|| w.id.clone());
        match &it.kind {
            ItemKind::Folder => {
                res.push(json!({"_id": it.id, "_type": "request_group", "parentId": parent, "name": it.name}))
            }
            ItemKind::Request(r) => {
                let plist = |v: &Vec<Pair>| -> Vec<Value> {
                    v.iter().map(|p| json!({"name": p.name, "value": p.value, "description": p.description, "disabled": !p.enabled})).collect()
                };
                let body = match r.body_kind {
                    BodyKind::None => json!({}),
                    BodyKind::FormUrlEncoded => {
                        json!({"mimeType": "application/x-www-form-urlencoded", "params": plist(&r.body_form)})
                    }
                    BodyKind::Multipart => json!({"mimeType": "multipart/form-data", "params": plist(&r.body_form)}),
                    BodyKind::Graphql => {
                        let vars = serde_json::from_str::<Value>(&r.body_vars).unwrap_or(Value::Null);
                        let mut o = serde_json::Map::new();
                        o.insert("query".into(), json!(r.body_text));
                        if !vars.is_null() {
                            o.insert("variables".into(), vars);
                        }
                        json!({"mimeType": "application/graphql", "text": Value::Object(o).to_string()})
                    }
                    k => json!({"mimeType": k.content_type().unwrap_or("text/plain"), "text": r.body_text}),
                };
                let auth = match r.auth.kind {
                    AuthKind::None => json!({}),
                    AuthKind::OAuth2 => {
                        json!({"type": "oauth2", "grantType": r.auth.g, "accessTokenUrl": r.auth.a, "clientId": r.auth.b, "clientSecret": r.auth.c, "scope": r.auth.d, "username": r.auth.e, "password": r.auth.f, "disabled": r.auth.disabled})
                    }
                    AuthKind::Digest => {
                        json!({"type": "digest", "username": r.auth.a, "password": r.auth.b, "disabled": r.auth.disabled})
                    }
                    AuthKind::Basic => {
                        json!({"type": "basic", "username": r.auth.a, "password": r.auth.b, "disabled": r.auth.disabled})
                    }
                    AuthKind::Bearer => {
                        json!({"type": "bearer", "token": r.auth.b, "prefix": r.auth.c, "disabled": r.auth.disabled})
                    }
                    AuthKind::ApiKey => {
                        json!({"type": "apikey", "key": r.auth.a, "value": r.auth.b, "addTo": if r.auth.c == "query" {"queryParams"} else {"header"}, "disabled": r.auth.disabled})
                    }
                };
                if r.proto == ReqProto::Ws {
                    res.push(json!({"_id": it.id, "_type": "websocket_request", "parentId": parent, "name": it.name, "url": r.url, "description": r.description, "headers": plist(&r.headers), "message": r.body_text}));
                    continue;
                }
                if r.proto == ReqProto::Grpc {
                    res.push(json!({"_id": it.id, "_type": "grpc_request", "parentId": parent, "name": it.name, "url": r.url, "description": r.description, "metadata": plist(&r.headers), "body": {"text": r.body_text}, "protoFilePath": r.grpc_proto, "protoMethodName": r.grpc_method}));
                    continue;
                }
                res.push(json!({
                    "_id": it.id, "_type": "request", "parentId": parent, "name": it.name,
                    "method": r.method, "url": r.url, "description": r.description, "preRequestScript": r.pre_script, "afterResponseScript": r.post_script,
                    "parameters": plist(&r.params), "pathParameters": plist(&r.path_params), "headers": plist(&r.headers),
                    "body": body, "authentication": auth,
                    "settingFollowRedirects": if r.follow_redirects { "global" } else { "off" },
                }));
            }
        }
    }
    serde_json::to_string_pretty(&json!({
        "_type": "export",
        "__export_format": 4,
        "__export_date": iso8601(now_secs()),
        "__export_source": "insomnia-rs",
        "resources": res,
    }))
    .unwrap_or_default()
}

/// Import an Insomnia v4 export (or a bare curl command). Returns new workspaces.
pub fn import(text: &str) -> Result<Vec<Workspace>, String> {
    let text = text.trim();
    if text.starts_with("curl") {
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
        return Ok(vec![w]);
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Not valid JSON: {e}"))?;
    let resources = v
        .get("resources")
        .and_then(|r| r.as_array())
        .ok_or("No `resources` array found; is this an Insomnia export?")?;

    let mut workspaces: Vec<Workspace> = vec![];
    // old id -> new id handled by keeping the ids
    for r in resources.iter().filter(|r| s(r, "_type") == "workspace") {
        let mut w = Workspace::new(&s(r, "name"));
        w.id = s(r, "_id");
        w.description = s(r, "description");
        workspaces.push(w);
    }
    if workspaces.is_empty() {
        return Err("Export contains no workspace".into());
    }

    let ws_ids: Vec<String> = workspaces.iter().map(|w| w.id.clone()).collect();
    let root_of = |mut pid: String| -> Option<usize> {
        // walk parentIds until we hit a workspace
        for _ in 0..64 {
            if let Some(i) = ws_ids.iter().position(|w| *w == pid) {
                return Some(i);
            }
            let next = resources
                .iter()
                .find(|r| s(r, "_id") == pid)
                .map(|r| s(r, "parentId"))?;
            pid = next;
        }
        None
    };

    for r in resources {
        let ty = s(r, "_type");
        let pid = s(r, "parentId");
        let Some(wi) = root_of(pid.clone()) else { continue };
        let is_ws_parent = workspaces[wi].id == pid;
        let parent = if is_ws_parent { None } else { Some(pid.clone()) };
        match ty.as_str() {
            "request_group" => workspaces[wi].items.push(Item {
                id: s(r, "_id"),
                parent,
                name: s(r, "name"),
                expanded: true,
                kind: ItemKind::Folder,
            }),
            "websocket_request" | "grpc_request" => {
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
                    rd.grpc_method = s(r, "protoMethodName");
                }
                workspaces[wi].items.push(Item {
                    id: s(r, "_id"),
                    parent,
                    name: s(r, "name"),
                    expanded: true,
                    kind: ItemKind::Request(Box::new(rd)),
                });
            }
            "request" => {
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
                if let Some(b) = r.get("body") {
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
                if let Some(a) = r.get("authentication") {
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
                                a: String::new(),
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
                        _ => {}
                    }
                }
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
                if is_ws_parent || s(r, "name") == "Base Environment" {
                    workspaces[wi].base_env = data;
                } else {
                    workspaces[wi].environments.push(Environment {
                        id: s(r, "_id"),
                        name: s(r, "name"),
                        data,
                        color: 0x7d69cb,
                    });
                }
            }
            _ => {}
        }
    }
    // Fresh ids avoid collisions with already-imported copies.
    for w in &mut workspaces {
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
        w.id = new_id("wrk");
    }
    Ok(workspaces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_import_roundtrip() {
        let mut w = Workspace::new("W");
        let fid = new_id("fld");
        w.items.push(Item {
            id: fid.clone(),
            parent: None,
            name: "F".into(),
            expanded: true,
            kind: ItemKind::Folder,
        });
        let mut r = RequestData::default();
        r.url = "https://a.b".into();
        r.body_kind = BodyKind::Json;
        r.body_text = "{}".into();
        w.items.push(Item {
            id: new_id("req"),
            parent: Some(fid),
            name: "R".into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
        let out = export_workspace(&w);
        let back = import(&out).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].items.len(), 2);
        assert_eq!(back[0].items[1].parent.as_deref(), Some(back[0].items[0].id.as_str()));
        assert_eq!(back[0].items[1].req().unwrap().body_kind, BodyKind::Json);
    }
}

// ---------------------------------------------------------------------------
// Other import formats: Postman v2.1, HAR, OpenAPI 3 / Swagger 2
// ---------------------------------------------------------------------------

/// Parse JSON, falling back to YAML.
fn parse_any(text: &str) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(v);
    }
    serde_yaml_ng::from_str::<Value>(text).map_err(|e| format!("Not valid JSON or YAML: {e}"))
}

/// Convert Postman `{{var}}` to Insomnia's `{{ _.var }}`.
fn pm_vars(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        match rest[i + 2..].find("}}") {
            Some(j) => {
                let name = rest[i + 2..i + 2 + j].trim();
                if name.starts_with('_') || name.contains(' ') || name.starts_with('$') {
                    out.push_str(&rest[i..i + 2 + j + 2]);
                } else {
                    out.push_str(&format!("{{{{ _.{name} }}}}"));
                }
                rest = &rest[i + 2 + j + 2..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn pm_kv(v: &Value, k: &str, vk: &str) -> Vec<Pair> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|p| Pair {
                    id: new_id("pair"),
                    name: pm_vars(&s(p, k)),
                    value: pm_vars(&s(p, vk)),
                    enabled: !p.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false),
                    description: s(p, "description"),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn pm_auth_field(list: &Value, key: &str) -> String {
    list.as_array()
        .and_then(|a| a.iter().find(|x| s(x, "key") == key))
        .map(|x| pm_vars(&s(x, "value")))
        .unwrap_or_default()
}

fn pm_auth(a: &Value) -> Option<Auth> {
    let ty = s(a, "type");
    match ty.as_str() {
        "bearer" => Some(Auth {
            kind: AuthKind::Bearer,
            a: String::new(),
            b: pm_auth_field(&a["bearer"], "token"),
            c: "Bearer".into(),
            disabled: false,
            ..Default::default()
        }),
        "basic" => Some(Auth {
            kind: AuthKind::Basic,
            a: pm_auth_field(&a["basic"], "username"),
            b: pm_auth_field(&a["basic"], "password"),
            c: "Bearer".into(),
            disabled: false,
            ..Default::default()
        }),
        "apikey" => Some(Auth {
            kind: AuthKind::ApiKey,
            a: pm_auth_field(&a["apikey"], "key"),
            b: pm_auth_field(&a["apikey"], "value"),
            c: if pm_auth_field(&a["apikey"], "in") == "query" {
                "query".into()
            } else {
                "header".into()
            },
            disabled: false,
            ..Default::default()
        }),
        _ => None,
    }
}

fn pm_items(items: &Value, parent: Option<String>, inherited_auth: &Option<Auth>, out: &mut Vec<Item>) {
    let Some(arr) = items.as_array() else { return };
    for it in arr {
        let name = s(it, "name");
        if let Some(children) = it.get("item") {
            let id = new_id("fld");
            out.push(Item {
                id: id.clone(),
                parent: parent.clone(),
                name: if name.is_empty() { "Folder".into() } else { name },
                expanded: true,
                kind: ItemKind::Folder,
            });
            pm_items(children, Some(id), inherited_auth, out);
            continue;
        }
        let Some(req) = it.get("request") else { continue };
        let mut r = RequestData::default();
        r.method = if s(req, "method").is_empty() {
            "GET".into()
        } else {
            s(req, "method").to_uppercase()
        };
        r.description = match req.get("description") {
            Some(Value::String(d)) => d.clone(),
            Some(o) => s(o, "content"),
            None => String::new(),
        };
        match req.get("url") {
            Some(Value::String(u)) => r.url = pm_vars(u),
            Some(u) => {
                let raw = pm_vars(&s(u, "raw"));
                r.url = raw.split('?').next().unwrap_or("").to_string();
                r.params = pm_kv(&u["query"], "key", "value");
            }
            None => {}
        }
        r.headers = pm_kv(&req["header"], "key", "value");
        if let Some(b) = req.get("body") {
            match s(b, "mode").as_str() {
                "raw" => {
                    let lang = b["options"]["raw"]["language"].as_str().unwrap_or("").to_string();
                    r.body_text = pm_vars(&s(b, "raw"));
                    r.body_kind = match lang.as_str() {
                        "json" => BodyKind::Json,
                        "xml" => BodyKind::Xml,
                        "" => {
                            if r.body_text.trim_start().starts_with(['{', '[']) {
                                BodyKind::Json
                            } else {
                                BodyKind::Text
                            }
                        }
                        _ => BodyKind::Text,
                    };
                }
                "urlencoded" => {
                    r.body_kind = BodyKind::FormUrlEncoded;
                    r.body_form = pm_kv(&b["urlencoded"], "key", "value");
                }
                "formdata" => {
                    r.body_kind = BodyKind::Multipart;
                    r.body_form = b["formdata"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|p| {
                                    let v = if s(p, "type") == "file" {
                                        format!("@{}", s(p, "src"))
                                    } else {
                                        pm_vars(&s(p, "value"))
                                    };
                                    Pair {
                                        id: new_id("pair"),
                                        name: pm_vars(&s(p, "key")),
                                        value: v,
                                        enabled: !p.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false),
                                        description: String::new(),
                                    }
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }
                "graphql" => {
                    r.body_kind = BodyKind::Graphql;
                    r.body_text = pm_vars(&s(&b["graphql"], "query"));
                    r.body_vars = pm_vars(&s(&b["graphql"], "variables"));
                }
                _ => {}
            }
        }
        if let Some(a) = req.get("auth").and_then(pm_auth).or_else(|| inherited_auth.clone()) {
            r.auth = a;
        }
        out.push(Item {
            id: new_id("req"),
            parent: parent.clone(),
            name: if name.is_empty() { r.url.clone() } else { name },
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
    }
}

pub fn import_postman(v: &Value) -> Result<Vec<Workspace>, String> {
    // Postman v2.x collections have an `info` object and/or an `item` array; anything else is not a Postman file.
    if !v["info"].is_object() && !v["item"].is_array() {
        return Err("Not a Postman collection: no info or item".into());
    }
    let mut w = Workspace::new(&s(&v["info"], "name"));
    if w.name.is_empty() {
        w.name = "Postman Collection".into();
    }
    w.description = match &v["info"]["description"] {
        Value::String(d) => d.clone(),
        _ => String::new(),
    };
    let mut env = serde_json::Map::new();
    if let Some(vars) = v.get("variable").and_then(|x| x.as_array()) {
        for var in vars {
            env.insert(s(var, "key"), Value::String(s(var, "value")));
        }
    }
    if !env.is_empty() {
        w.base_env = serde_json::to_string_pretty(&Value::Object(env)).unwrap_or_default();
    }
    let auth = v.get("auth").and_then(pm_auth);
    pm_items(&v["item"], None, &auth, &mut w.items);
    Ok(vec![w])
}

pub fn import_har(v: &Value) -> Result<Vec<Workspace>, String> {
    let entries = v["log"]["entries"].as_array().ok_or("HAR file has no log.entries")?;
    let mut w = Workspace::new("HAR Import");
    for e in entries {
        let rq = &e["request"];
        let mut r = RequestData::default();
        r.method = s(rq, "method").to_uppercase();
        let full = s(rq, "url");
        r.url = full.split('?').next().unwrap_or("").to_string();
        r.params = rq["queryString"]
            .as_array()
            .map(|a| a.iter().map(|p| Pair::new(&s(p, "name"), &s(p, "value"))).collect())
            .unwrap_or_default();
        r.headers = rq["headers"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|h| !s(h, "name").starts_with(':'))
                    .map(|h| Pair::new(&s(h, "name"), &s(h, "value")))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(pd) = rq.get("postData") {
            let mime = s(pd, "mimeType");
            if mime.contains("x-www-form-urlencoded") {
                r.body_kind = BodyKind::FormUrlEncoded;
                r.body_form = pd["params"]
                    .as_array()
                    .map(|a| a.iter().map(|p| Pair::new(&s(p, "name"), &s(p, "value"))).collect())
                    .unwrap_or_default();
            } else if mime.contains("multipart") {
                r.body_kind = BodyKind::Multipart;
                r.body_form = pd["params"]
                    .as_array()
                    .map(|a| a.iter().map(|p| Pair::new(&s(p, "name"), &s(p, "value"))).collect())
                    .unwrap_or_default();
            } else {
                r.body_text = s(pd, "text");
                r.body_kind = if mime.contains("json") {
                    BodyKind::Json
                } else if mime.contains("xml") {
                    BodyKind::Xml
                } else {
                    BodyKind::Text
                };
            }
            // Content-Type is implied by the body kind.
            r.headers.retain(|h| !h.name.eq_ignore_ascii_case("content-type"));
        }
        let path = r
            .url
            .split("://")
            .nth(1)
            .and_then(|x| x.find('/').map(|i| x[i..].to_string()))
            .unwrap_or_default();
        let name = format!("{} {}", r.method, if path.is_empty() { r.url.clone() } else { path });
        w.items.push(Item {
            id: new_id("req"),
            parent: None,
            name,
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
    }
    Ok(vec![w])
}

/// Build an example JSON value from an OpenAPI schema (resolving local $refs).
fn schema_example(root: &Value, schema: &Value, depth: usize) -> Value {
    if depth > 6 {
        return Value::Null;
    }
    if let Some(r) = schema.get("$ref").and_then(|r| r.as_str()) {
        let mut cur = root;
        for part in r.trim_start_matches("#/").split('/') {
            cur = &cur[part];
        }
        return schema_example(root, cur, depth + 1);
    }
    if let Some(e) = schema.get("example") {
        return e.clone();
    }
    if let Some(d) = schema.get("default") {
        return d.clone();
    }
    if let Some(e) = schema.get("enum").and_then(|e| e.as_array()).and_then(|e| e.first()) {
        return e.clone();
    }
    for key in ["allOf", "oneOf", "anyOf"] {
        if let Some(arr) = schema.get(key).and_then(|a| a.as_array()) {
            if key == "allOf" {
                let mut m = serde_json::Map::new();
                for sub in arr {
                    if let Value::Object(o) = schema_example(root, sub, depth + 1) {
                        m.extend(o);
                    }
                }
                return Value::Object(m);
            }
            if let Some(f) = arr.first() {
                return schema_example(root, f, depth + 1);
            }
        }
    }
    match schema
        .get("type")
        .and_then(|t| t.as_str())
        .unwrap_or(if schema.get("properties").is_some() {
            "object"
        } else {
            ""
        }) {
        "object" => {
            let mut m = serde_json::Map::new();
            if let Some(props) = schema.get("properties").and_then(|p| p.as_object()) {
                for (k, v) in props {
                    m.insert(k.clone(), schema_example(root, v, depth + 1));
                }
            }
            Value::Object(m)
        }
        "array" => Value::Array(vec![schema_example(root, &schema["items"], depth + 1)]),
        "integer" | "number" => json!(0),
        "boolean" => json!(true),
        "string" => match s(schema, "format").as_str() {
            "date-time" => json!("2020-01-01T00:00:00Z"),
            "date" => json!("2020-01-01"),
            "uuid" => json!("00000000-0000-0000-0000-000000000000"),
            _ => json!("string"),
        },
        _ => Value::Null,
    }
}

pub fn import_openapi(v: &Value) -> Result<Vec<Workspace>, String> {
    let mut w = Workspace::new(&s(&v["info"], "title"));
    if w.name.is_empty() {
        w.name = "OpenAPI Import".into();
    }
    w.description = s(&v["info"], "description");
    // base url
    let base = if let Some(u) = v["servers"].as_array().and_then(|a| a.first()).map(|x| s(x, "url")) {
        u
    } else if v.get("swagger").is_some() {
        let scheme = v["schemes"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|x| x.as_str())
            .unwrap_or("https")
            .to_string();
        format!("{scheme}://{}{}", s(v, "host"), s(v, "basePath"))
    } else {
        "http://localhost".into()
    };
    w.base_env = serde_json::to_string_pretty(&json!({ "base_url": base.trim_end_matches('/') })).unwrap_or_default();

    let paths = v["paths"].as_object().ok_or("No `paths` found in the specification")?;
    let mut folders: std::collections::HashMap<String, String> = Default::default();
    for (path, ops) in paths {
        let Some(ops) = ops.as_object() else { continue };
        for (method, op) in ops {
            if !["get", "post", "put", "patch", "delete", "head", "options"].contains(&method.as_str()) {
                continue;
            }
            let mut r = RequestData::default();
            r.method = method.to_uppercase();
            // {id} -> :id
            let mut url_path = String::new();
            let mut in_brace = false;
            for ch in path.chars() {
                match ch {
                    '{' => {
                        in_brace = true;
                        url_path.push(':');
                    }
                    '}' => in_brace = false,
                    c => {
                        let _ = in_brace;
                        url_path.push(c)
                    }
                }
            }
            r.url = format!("{{{{ _.base_url }}}}{url_path}");
            let all_params: Vec<&Value> = ops
                .get("parameters")
                .and_then(|p| p.as_array())
                .into_iter()
                .flatten()
                .chain(op["parameters"].as_array().into_iter().flatten())
                .collect();
            for prm in all_params {
                let prm = if let Some(rf) = prm.get("$ref").and_then(|x| x.as_str()) {
                    let mut cur = v;
                    for part in rf.trim_start_matches("#/").split('/') {
                        cur = &cur[part];
                    }
                    cur
                } else {
                    prm
                };
                let ex = prm
                    .get("example")
                    .or_else(|| prm["schema"].get("example"))
                    .or_else(|| prm["schema"].get("default"))
                    .map(|e| match e {
                        Value::String(x) => x.clone(),
                        o => o.to_string(),
                    });
                match s(prm, "in").as_str() {
                    "query" => {
                        let mut p = Pair::new(&s(prm, "name"), &ex.unwrap_or_default());
                        p.enabled = prm.get("required").and_then(|x| x.as_bool()).unwrap_or(false);
                        p.description = s(prm, "description");
                        r.params.push(p);
                    }
                    "header" => {
                        let mut p = Pair::new(&s(prm, "name"), &ex.unwrap_or_default());
                        p.enabled = prm.get("required").and_then(|x| x.as_bool()).unwrap_or(false);
                        r.headers.push(p);
                    }
                    "path" => r.path_params.push(Pair::new(&s(prm, "name"), &ex.unwrap_or_default())),
                    _ => {}
                }
            }
            if let Some(content) = op["requestBody"]["content"].as_object()
                && let Some((mime, media)) = content
                    .iter()
                    .find(|(m, _)| m.contains("json"))
                    .or_else(|| content.iter().next())
            {
                if mime.contains("json") {
                    r.body_kind = BodyKind::Json;
                    let ex = media
                        .get("example")
                        .cloned()
                        .unwrap_or_else(|| schema_example(v, &media["schema"], 0));
                    r.body_text = serde_json::to_string_pretty(&ex).unwrap_or_default();
                } else if mime.contains("x-www-form-urlencoded") || mime.contains("multipart") {
                    r.body_kind = if mime.contains("multipart") {
                        BodyKind::Multipart
                    } else {
                        BodyKind::FormUrlEncoded
                    };
                    if let Value::Object(o) = schema_example(v, &media["schema"], 0) {
                        for (k, val) in o {
                            r.body_form.push(Pair::new(
                                &k,
                                &match val {
                                    Value::String(x) => x,
                                    o => o.to_string(),
                                },
                            ));
                        }
                    }
                }
            }
            r.description = {
                let d = s(op, "description");
                if d.is_empty() { s(op, "summary") } else { d }
            };
            let name = {
                let sm = s(op, "summary");
                if sm.is_empty() {
                    format!("{} {}", r.method, path)
                } else {
                    sm
                }
            };
            let parent = op["tags"]
                .as_array()
                .and_then(|t| t.first())
                .and_then(|t| t.as_str())
                .map(|tag| {
                    folders
                        .entry(tag.to_string())
                        .or_insert_with(|| {
                            let id = new_id("fld");
                            w.items.push(Item {
                                id: id.clone(),
                                parent: None,
                                name: tag.to_string(),
                                expanded: true,
                                kind: ItemKind::Folder,
                            });
                            id
                        })
                        .clone()
                });
            w.items.push(Item {
                id: new_id("req"),
                parent,
                name,
                expanded: true,
                kind: ItemKind::Request(Box::new(r)),
            });
        }
    }
    Ok(vec![w])
}

/// Entry point used by the app: detects the format and converts.
pub fn import_any(text: &str) -> Result<Vec<Workspace>, String> {
    let t = text.trim();
    if t.starts_with("curl") {
        return import(t);
    }
    let v = parse_any(t)?;
    if v.get("_type").and_then(|x| x.as_str()) == Some("export") || v.get("resources").is_some() {
        return import(&serde_json::to_string(&v).unwrap_or_default());
    }
    if v["info"]["schema"]
        .as_str()
        .map(|x| x.contains("postman"))
        .unwrap_or(false)
        || (v.get("item").is_some() && v.get("info").is_some())
    {
        return import_postman(&v);
    }
    if v["log"]["entries"].is_array() {
        return import_har(&v);
    }
    if v.get("openapi").is_some() || v.get("swagger").is_some() {
        return import_openapi(&v);
    }
    Err(
        "Unrecognised format. Supported: Insomnia v4, Postman v2.1, HAR, OpenAPI/Swagger (JSON or YAML) and cURL."
            .into(),
    )
}

#[cfg(test)]
mod import_tests {
    use super::*;

    #[test]
    fn postman() {
        let t = r#"{"info":{"name":"P","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
          "variable":[{"key":"host","value":"x.io"}],
          "item":[{"name":"F","item":[{"name":"r","request":{"method":"POST","header":[{"key":"A","value":"b"}],
          "url":{"raw":"https://{{host}}/a?q=1","query":[{"key":"q","value":"1"}]},
          "body":{"mode":"raw","raw":"{\"a\":1}","options":{"raw":{"language":"json"}}},
          "auth":{"type":"bearer","bearer":[{"key":"token","value":"{{tok}}"}]}}}]}]}"#;
        let ws = import_any(t).unwrap();
        assert_eq!(ws[0].items.len(), 2);
        let r = ws[0].items[1].req().unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.url, "https://{{ _.host }}/a");
        assert_eq!(r.body_kind, BodyKind::Json);
        assert_eq!(r.auth.b, "{{ _.tok }}");
        assert!(ws[0].base_env.contains("x.io"));
    }

    #[test]
    fn har() {
        let t = r#"{"log":{"entries":[{"request":{"method":"GET","url":"https://a.b/c?d=e","headers":[],"queryString":[{"name":"d","value":"e"}]}}]}}"#;
        let ws = import_any(t).unwrap();
        let r = ws[0].items[0].req().unwrap();
        assert_eq!(r.url, "https://a.b/c");
        assert_eq!(r.params[0].name, "d");
        assert_eq!(ws[0].items[0].name, "GET /c?d=e".split('?').next().unwrap().to_string());
    }

    #[test]
    fn openapi_yaml() {
        let t = "openapi: 3.0.0\ninfo:\n  title: Pets\nservers:\n  - url: https://p.io/v1\npaths:\n  /pets/{id}:\n    get:\n      summary: Get pet\n      tags: [pets]\n      parameters:\n        - name: id\n          in: path\n          required: true\n        - name: verbose\n          in: query\n  /pets:\n    post:\n      requestBody:\n        content:\n          application/json:\n            schema:\n              type: object\n              properties:\n                name: {type: string}\n                age: {type: integer}\n";
        let ws = import_any(t).unwrap();
        let w = &ws[0];
        assert_eq!(w.name, "Pets");
        assert!(w.base_env.contains("https://p.io/v1"));
        let get = w.items.iter().find(|i| i.name == "Get pet").unwrap().req().unwrap();
        assert_eq!(get.url, "{{ _.base_url }}/pets/:id");
        assert_eq!(get.params[0].name, "verbose");
        let post = w
            .items
            .iter()
            .find(|i| i.req().map(|r| r.method == "POST").unwrap_or(false))
            .unwrap()
            .req()
            .unwrap();
        assert!(post.body_text.contains("\"name\": \"string\""));
        assert!(w.items.iter().any(|i| i.is_folder() && i.name == "pets"));
    }

    #[test]
    fn ws_and_grpc_roundtrip() {
        let mut w = Workspace::new("T");
        let ws = RequestData {
            proto: ReqProto::Ws,
            url: "wss://x.test/s".into(),
            body_text: "ping".into(),
            headers: vec![Pair::new("X-A", "1")],
            ..Default::default()
        };
        let gr = RequestData {
            proto: ReqProto::Grpc,
            url: "localhost:50051".into(),
            body_text: "{\"name\":\"a\"}".into(),
            grpc_proto: "/p/hello.proto".into(),
            grpc_method: "/h.Greeter/SayHello".into(),
            headers: vec![Pair::new("authorization", "t")],
            ..Default::default()
        };
        w.items.push(Item {
            id: "w1".into(),
            parent: None,
            name: "sock".into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(ws)),
        });
        w.items.push(Item {
            id: "g1".into(),
            parent: None,
            name: "rpc".into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(gr)),
        });
        let back = import(&export_workspace(&w)).unwrap();
        let rs: Vec<_> = back[0].items.iter().filter_map(|i| i.req()).collect();
        assert_eq!(rs.len(), 2);
        let a = rs.iter().find(|r| r.proto == ReqProto::Ws).unwrap();
        assert_eq!(
            (a.url.as_str(), a.body_text.as_str(), a.headers[0].name.as_str()),
            ("wss://x.test/s", "ping", "X-A")
        );
        let b = rs.iter().find(|r| r.proto == ReqProto::Grpc).unwrap();
        assert_eq!(
            (
                b.grpc_proto.as_str(),
                b.grpc_method.as_str(),
                b.headers[0].value.as_str()
            ),
            ("/p/hello.proto", "/h.Greeter/SayHello", "t")
        );
    }
}

#[cfg(test)]
mod malformed_input_tests {
    use super::{import, import_any, import_har, import_openapi, import_postman};

    #[test]
    fn empty_and_garbage_input_is_an_error_not_a_panic() {
        assert!(import("").is_err());
        assert!(import("   ").is_err());
        assert!(import("{not json").is_err());
        assert!(import_any("").is_err());
        assert!(import_any("<<<>>>").is_err());
    }

    #[test]
    fn unknown_json_shapes_are_rejected() {
        let v = serde_json::json!({"hello": "world"});
        assert!(import_postman(&v).is_err());
        assert!(import_har(&v).is_err());
        assert!(import_openapi(&v).is_err());
        assert!(import(&v.to_string()).is_err());
    }

    #[test]
    fn empty_collections_import_without_requests() {
        let postman = serde_json::json!({"info": {"name": "empty"}, "item": []});
        let ws = import_postman(&postman).expect("postman import");
        assert_eq!(ws.len(), 1);
        assert!(ws[0].items.is_empty());

        let har = serde_json::json!({"log": {"entries": []}});
        let ws = import_har(&har).expect("har import");
        assert!(ws.iter().all(|w| w.items.iter().all(|i| i.req().is_none())));
    }

    #[test]
    fn openapi_without_paths_produces_no_requests() {
        let v = serde_json::json!({"openapi": "3.0.0", "info": {"title": "t"}, "paths": {}});
        let ws = import_openapi(&v).expect("openapi import");
        assert!(ws.iter().all(|w| w.items.iter().all(|i| i.req().is_none())));
    }

    #[test]
    fn a_wrong_type_inside_a_known_shape_does_not_panic() {
        // `item` should be an array; a string must be ignored rather than crash the importer.
        let v = serde_json::json!({"info": {"name": "x"}, "item": "oops"});
        let _ = import_postman(&v);
        let har = serde_json::json!({"log": {"entries": [42, null, "x"]}});
        let _ = import_har(&har);
    }
}

#[cfg(test)]
mod export_coverage_tests {
    use super::*;

    fn request(kind: ItemKind) -> Item {
        Item {
            id: new_id("req"),
            parent: None,
            name: "R".into(),
            expanded: false,
            kind,
        }
    }

    /// Every body and auth variant, both protocols, folders, environments and disabled pairs must survive
    /// an export followed by an import.
    #[test]
    fn every_body_auth_and_protocol_round_trips() {
        let mut w = Workspace::new("All");
        w.base_env = r#"{"host":"h"}"#.into();
        w.environments.push(Environment {
            id: new_id("env"),
            name: "Dev".into(),
            data: r#"{"host":"dev"}"#.into(),
            color: 0,
        });
        w.environments.push(Environment {
            id: new_id("env"),
            name: "Broken".into(),
            data: "not json".into(),
            color: 0,
        });
        let folder = new_id("fld");
        w.items.push(Item {
            id: folder.clone(),
            parent: None,
            name: "F".into(),
            expanded: true,
            kind: ItemKind::Folder,
        });

        let bodies = [
            BodyKind::None,
            BodyKind::Json,
            BodyKind::FormUrlEncoded,
            BodyKind::Multipart,
            BodyKind::Graphql,
            BodyKind::Xml,
            BodyKind::Yaml,
            BodyKind::Text,
        ];
        let auths = [
            AuthKind::None,
            AuthKind::Basic,
            AuthKind::Bearer,
            AuthKind::ApiKey,
            AuthKind::Digest,
            AuthKind::OAuth2,
        ];
        for (i, body) in bodies.iter().enumerate() {
            let mut r = RequestData::default();
            r.url = format!("https://x.test/{i}");
            r.body_kind = *body;
            r.body_text = "{\"q\": 1}".into();
            r.body_form = vec![Pair::new("k", "v")];
            r.body_vars = if i % 2 == 0 {
                r#"{"id": 3}"#.into()
            } else {
                "not json".into()
            };
            r.follow_redirects = i % 2 == 0;
            let mut disabled = Pair::new("off", "1");
            disabled.enabled = false;
            disabled.description = "note".into();
            r.params = vec![disabled];
            r.headers = vec![Pair::new("H", "v")];
            r.path_params = vec![Pair::new("p", "1")];
            r.pre_script = "pre".into();
            r.post_script = "post".into();
            w.items.push(Item {
                parent: Some(folder.clone()),
                ..request(ItemKind::Request(Box::new(r)))
            });
        }
        for (i, kind) in auths.iter().enumerate() {
            let mut r = RequestData::default();
            r.url = format!("https://a.test/{i}");
            r.auth = Auth {
                kind: *kind,
                a: "a".into(),
                b: "b".into(),
                c: if i == 3 { "query".into() } else { "Bearer".into() },
                d: "scope".into(),
                e: "user".into(),
                f: "pw".into(),
                g: "https://tok".into(),
                disabled: i == 1,
            };
            w.items.push(request(ItemKind::Request(Box::new(r))));
        }
        let mut ws = RequestData::default();
        ws.proto = ReqProto::Ws;
        ws.url = "wss://w.test".into();
        ws.body_text = "hello".into();
        ws.headers = vec![Pair::new("Sec", "1")];
        w.items.push(request(ItemKind::Request(Box::new(ws))));
        let mut grpc = RequestData::default();
        grpc.proto = ReqProto::Grpc;
        grpc.url = "grpc://g.test".into();
        grpc.grpc_proto = "svc.proto".into();
        grpc.grpc_method = "pkg.Svc/Call".into();
        w.items.push(request(ItemKind::Request(Box::new(grpc))));

        let out = export_workspace(&w);
        assert!(out.contains("\"__export_format\": 4"));
        let back = import(&out).expect("own export must import");
        assert_eq!(back.len(), 1);
        let items = &back[0].items;
        // 1 folder + 8 body requests + 6 auth requests + ws + grpc
        assert_eq!(items.len(), 17);
        assert_eq!(
            back[0].environments.len(),
            2,
            "an environment with invalid JSON is still exported, as {{}}"
        );
        assert!(back[0].base_env.contains("\"host\""));
        assert!(
            items
                .iter()
                .any(|i| i.name == "R" && i.req().is_some_and(|r| r.proto == ReqProto::Ws))
        );
        assert!(items.iter().any(|i| i.req().is_some_and(|r| r.proto == ReqProto::Grpc)));
    }
}
