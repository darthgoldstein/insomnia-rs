#![allow(clippy::field_reassign_with_default)]
//! Postman collections: v2.0 and v2.1 import.

use super::*;

/// Convert Postman `{{var}}` to Insomnia's `{{ _.var }}`.
pub(crate) fn pm_vars(s: &str) -> String {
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

pub(crate) fn pm_kv(v: &Value, k: &str, vk: &str) -> Vec<Pair> {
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

pub(crate) fn pm_auth_field(list: &Value, key: &str) -> String {
    list.as_array()
        .and_then(|a| a.iter().find(|x| s(x, "key") == key))
        .map(|x| pm_vars(&s(x, "value")))
        .unwrap_or_default()
}

pub(crate) fn pm_auth(a: &Value) -> Option<Auth> {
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

pub(crate) fn pm_items(items: &Value, parent: Option<String>, inherited_auth: &Option<Auth>, out: &mut Vec<Item>) {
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
            let folder_auth = it.get("auth").and_then(pm_auth).or_else(|| inherited_auth.clone());
            pm_items(children, Some(id), &folder_auth, out);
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
