#![allow(clippy::field_reassign_with_default)]
//! HAR archives: browser network captures.

use super::*;

/// A piece of a HAR file rather than a whole one: a single entry (with its `request`) or a bare request.
pub(crate) fn is_har_fragment(v: &Value) -> bool {
    let request = v.get("request").unwrap_or(v);
    request.get("method").is_some_and(Value::is_string) && request.get("url").is_some_and(Value::is_string)
}

pub fn import_har(v: &Value) -> Result<Vec<Workspace>, String> {
    let fragment;
    let entries = match v["log"]["entries"].as_array() {
        Some(entries) => entries,
        None if is_har_fragment(v) => {
            fragment = [if v.get("request").is_some() {
                v.clone()
            } else {
                json!({ "request": v })
            }];
            &fragment[..]
        }
        None => return Err("HAR file has no log.entries".into()),
    };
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
            let params = form_params(pd);
            // Without a MIME type, fields decide it: a file needs multipart, plain fields are a URL-encoded form.
            let has_file = params.iter().any(|p| p.value.starts_with('@'));
            if mime.contains("multipart") || (mime.is_empty() && has_file) {
                r.body_kind = BodyKind::Multipart;
                r.body_form = params;
            } else if mime.contains("x-www-form-urlencoded") || (mime.is_empty() && !params.is_empty()) {
                r.body_kind = BodyKind::FormUrlEncoded;
                r.body_form = params;
            } else if mime.is_empty() && s(pd, "text").is_empty() {
                // An empty postData object: no body.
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
        let name = match s(rq, "comment") {
            c if !c.is_empty() => c,
            _ => format!("{} {}", r.method, if path.is_empty() { r.url.clone() } else { path }),
        };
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

/// A HAR body's fields. A file field (one with a `fileName`) holds `@` and its path, as a multipart form does here.
fn form_params(post_data: &Value) -> Vec<Pair> {
    post_data["params"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|p| {
                    let file = p.get("fileName").or_else(|| p.get("filename")).and_then(Value::as_str);
                    match file {
                        Some(path) if !path.is_empty() => Pair::new(&s(p, "name"), &format!("@{path}")),
                        _ => Pair::new(&s(p, "name"), &s(p, "value")),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}
