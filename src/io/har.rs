#![allow(clippy::field_reassign_with_default)]
//! HAR archives: browser network captures.

use super::*;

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
