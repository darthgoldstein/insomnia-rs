#![allow(clippy::field_reassign_with_default)]
//! OpenAPI 3 and Swagger 2 specifications.

use super::*;

/// Build an example JSON value from an OpenAPI schema (resolving local $refs).
pub(crate) fn schema_example(root: &Value, schema: &Value, depth: usize) -> Value {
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
            let url_path: String = path
                .chars()
                .filter_map(|c| match c {
                    '{' => Some(':'),
                    '}' => None,
                    c => Some(c),
                })
                .collect();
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
