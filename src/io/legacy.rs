//! Older Insomnia exports (formats 1 and 2), rewritten into the format 4 shape that [`import`] reads.
//!
//! Format 1 came from the Chrome app: folders (`request_group` items) holding their requests, a body as a plain
//! string with its kind in `__insomnia.format`, and a folder's variables under `environments.base`. Format 2 is a flat
//! `resources` list like format 4, but a body is still a plain string and basic auth carries no `type`.

use super::*;

/// The id format 1 and 2 exports give the workspace they never include.
const WORKSPACE_ID: &str = "__WORKSPACE_ID__";

/// The export rewritten as format 4, or `None` when it is not a format 1 or 2 export.
pub(crate) fn upgrade_legacy_insomnia(v: &Value) -> Option<Value> {
    let format = v.get("__export_format").and_then(Value::as_u64);
    let resources = match format {
        Some(1) => from_format_1(v.get("items")?.as_array()?),
        Some(2) => from_format_2(v.get("resources")?.as_array()?),
        _ => return None,
    };
    Some(json!({ "_type": "export", "__export_format": 4, "resources": resources }))
}

fn workspace(name: &str) -> Value {
    json!({ "_id": WORKSPACE_ID, "_type": "workspace", "parentId": null, "name": name })
}

/// A folder's own variables become an environment resource inside that folder.
fn folder_environment(folder_id: &str, data: &Value) -> Value {
    json!({
        "_id": format!("{folder_id}_env"),
        "_type": "environment",
        "parentId": folder_id,
        "name": "Folder environment",
        "data": data,
    })
}

fn from_format_1(items: &[Value]) -> Vec<Value> {
    let mut out = vec![workspace("Insomnia v1 import")];
    let mut requests = 0;
    for (n, item) in items.iter().enumerate() {
        if s(item, "_type") == "request" {
            requests += 1;
            out.push(request_from_format_1(item, WORKSPACE_ID, requests));
            continue;
        }
        let folder_id = format!("__GRP_{}__", n + 1);
        let name = match s(item, "name") {
            n if n.is_empty() => "Imported folder".to_string(),
            n => n,
        };
        out.push(json!({ "_id": folder_id, "_type": "request_group", "parentId": WORKSPACE_ID, "name": name }));
        if let Some(base) = item.pointer("/environments/base").filter(|b| b.is_object()) {
            out.push(folder_environment(&folder_id, base));
        }
        for r in item.get("requests").and_then(Value::as_array).into_iter().flatten() {
            requests += 1;
            out.push(request_from_format_1(r, &folder_id, requests));
        }
    }
    out
}

/// The MIME type a format 1 `__insomnia.format` names.
fn format_1_mime(format: &str) -> &'static str {
    match format {
        "form" => "application/x-www-form-urlencoded",
        "json" => "application/json",
        "xml" => "application/xml",
        "text" => "text/plain",
        _ => "",
    }
}

fn header_value(headers: &[Value], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|h| s(h, "name").eq_ignore_ascii_case(name))
        .map(|h| s(h, "value"))
}

fn request_from_format_1(r: &Value, parent: &str, n: usize) -> Value {
    let mut headers: Vec<Value> = r.get("headers").and_then(Value::as_array).cloned().unwrap_or_default();
    let format_mime = format_1_mime(&s(&r["__insomnia"], "format"));
    let mime = header_value(&headers, "content-type").unwrap_or_else(|| format_mime.to_string());
    if header_value(&headers, "content-type").is_none() && !format_mime.is_empty() {
        headers.push(json!({ "name": "Content-Type", "value": format_mime }));
    }
    let name = match s(r, "name") {
        n if !n.is_empty() => n,
        _ if !s(r, "url").is_empty() => s(r, "url"),
        _ => format!("Request {n}"),
    };
    let mut out = json!({
        "_id": match s(r, "_id") { id if id.is_empty() => format!("__REQ_{n}__"), id => id },
        "_type": "request",
        "parentId": parent,
        "name": name,
        "url": s(r, "url"),
        "method": match s(r, "method") { m if m.is_empty() => "GET".to_string(), m => m },
        "headers": headers,
        "parameters": r.get("params").cloned().unwrap_or_else(|| json!([])),
        "body": string_body(&mime, &s(r, "body")),
    });
    if let Some(a) = basic_auth(r.get("authentication")) {
        out["authentication"] = a;
    }
    out
}

fn from_format_2(resources: &[Value]) -> Vec<Value> {
    let mut out = vec![];
    if !resources.iter().any(|r| s(r, "_type") == "workspace") {
        out.push(workspace("Insomnia v2 import"));
    }
    for r in resources {
        let mut r = r.clone();
        match s(&r, "_type").as_str() {
            "request" => {
                if let Some(text) = r.get("body").and_then(Value::as_str).map(str::to_string) {
                    let headers = r.get("headers").and_then(Value::as_array).cloned().unwrap_or_default();
                    let mime = header_value(&headers, "content-type").unwrap_or_default();
                    r["body"] = string_body(&mime, &text);
                }
                if let Some(a) = basic_auth(r.get("authentication")) {
                    r["authentication"] = a;
                }
                out.push(r);
            }
            "request_group" => {
                let env = r.get("environment").filter(|e| e.is_object()).cloned();
                let id = s(&r, "_id");
                out.push(r);
                if let Some(env) = env {
                    out.push(folder_environment(&id, &env));
                }
            }
            _ => out.push(r),
        }
    }
    out
}

/// A body that was saved as a plain string, as a format 4 body object. A form body is split into its fields.
fn string_body(content_type: &str, text: &str) -> Value {
    let mime = content_type.split(';').next().unwrap_or("").trim().to_string();
    if mime.contains("x-www-form-urlencoded") || mime.contains("multipart") {
        let params: Vec<Value> = text
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (name, value) = p.split_once('=').unwrap_or((p, ""));
                json!({ "name": crate::http::pct_decode(name), "value": crate::http::pct_decode(value) })
            })
            .collect();
        return json!({ "mimeType": mime, "params": params });
    }
    json!({ "mimeType": mime, "text": text })
}

/// Formats 1 and 2 only had basic auth, written as a username and password with no `type`.
fn basic_auth(a: Option<&Value>) -> Option<Value> {
    let a = a.filter(|a| a.is_object())?;
    if !s(a, "type").is_empty() {
        return None;
    }
    if a.get("username").is_none() && a.get("password").is_none() {
        return None;
    }
    Some(json!({ "type": "basic", "username": s(a, "username"), "password": s(a, "password") }))
}

/// A Postman environment or globals export, as an environment holding its enabled values.
pub fn postman_environment(text: &str) -> Option<Environment> {
    postman_environment_value(&parse_any(text.trim()).ok()?)
}

/// [`postman_environment`] for a value already parsed.
pub(crate) fn postman_environment_value(v: &Value) -> Option<Environment> {
    let scope = s(v, "_postman_variable_scope");
    if scope != "environment" && scope != "globals" {
        return None;
    }
    let mut data = serde_json::Map::new();
    for value in v.get("values").and_then(Value::as_array).into_iter().flatten() {
        if value.get("enabled").and_then(Value::as_bool).unwrap_or(true) {
            data.insert(s(value, "key"), value.get("value").cloned().unwrap_or(Value::Null));
        }
    }
    let name = match s(v, "name") {
        n if n.is_empty() && scope == "globals" => "Postman Globals".to_string(),
        n if n.is_empty() => "Postman Environment".to_string(),
        n => n,
    };
    Some(Environment {
        id: new_id("env"),
        name,
        data: serde_json::to_string_pretty(&Value::Object(data)).unwrap_or_else(|_| "{}".into()),
        color: 0x7d69cb,
        private: false,
        parent: None,
    })
}
