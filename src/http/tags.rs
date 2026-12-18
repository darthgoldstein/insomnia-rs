//! Response chaining tags and tag argument parsing.

use super::*;

/// Split the argument list of a tag on top-level commas, stripping surrounding quotes.
pub fn tag_args(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut q: Option<char> = None;
    for c in s.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '\'') | (None, '"') => q = Some(c),
            (None, ',') => out.push(std::mem::take(&mut cur).trim().to_string()),
            (None, c) => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// Replace `{% response 'body', 'req_id', 'filter' %}` tags using `lookup(request_id)`.
pub fn resolve_response_tags(s: &str, lookup: &dyn Fn(&str) -> Option<Response>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{%") {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find("%}") else { break };
        let inner = rest[i + 2..i + j].trim();
        let tag = &rest[i..i + j + 2];
        rest = &rest[i + j + 2..];
        let Some(args) = inner.strip_prefix("response") else {
            out.push_str(tag);
            continue;
        };
        let a = tag_args(args.trim());
        let (attr, id) = (
            a.first().map(String::as_str).unwrap_or("body"),
            a.get(1).cloned().unwrap_or_default(),
        );
        let filter = a.get(2).cloned().unwrap_or_default();
        let filter = match filter.strip_prefix("b64::") {
            Some(x) => x
                .split("::")
                .next()
                .and_then(base64_decode)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default(),
            None => filter,
        };
        let Some(r) = lookup(&id) else {
            out.push_str(&format!("[no response for {id}]"));
            continue;
        };
        let val = match attr {
            "url" => r.url.clone(),
            "raw" => r.text(),
            "header" => r
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&filter))
                .map(|(_, v)| v.clone())
                .unwrap_or_default(),
            _ => {
                let t = r.text();
                if filter.trim().is_empty() {
                    t
                } else {
                    match json_filter(&t, &filter) {
                        Ok(v) => match serde_json::from_str::<serde_json::Value>(&v) {
                            Ok(serde_json::Value::String(s)) => s,
                            Ok(serde_json::Value::Array(a)) if a.len() == 1 => match &a[0] {
                                serde_json::Value::String(s) => s.clone(),
                                o => o.to_string(),
                            },
                            Ok(o) => o.to_string(),
                            Err(_) => v,
                        },
                        Err(e) => format!("[{e}]"),
                    }
                }
            }
        };
        out.push_str(&val);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
pub(crate) mod chain_tests {
    use super::*;
    #[test]
    fn response_tag() {
        let r = Response {
            body: br#"{"user":{"id":42,"name":"ann"},"list":["x"]}"#.to_vec(),
            url: "http://u/".into(),
            headers: vec![("X-T".into(), "h".into())],
            ..Default::default()
        };
        let look = |id: &str| if id == "req_1" { Some(r.clone()) } else { None };
        // b64 of "$.user.id" is JC51c2VyLmlk
        assert_eq!(
            resolve_response_tags(
                "a/{% response 'body', 'req_1', 'b64::JC51c2VyLmlk::46b', 'never', 60 %}/z",
                &look
            ),
            "a/42/z"
        );
        assert_eq!(
            resolve_response_tags("{% response 'body', 'req_1', '$.user.name' %}", &look),
            "ann"
        );
        assert_eq!(
            resolve_response_tags("{% response 'header', 'req_1', 'x-t' %}", &look),
            "h"
        );
        assert_eq!(resolve_response_tags("{% uuid %} keep", &look), "{% uuid %} keep");
        assert!(resolve_response_tags("{% response 'body', 'nope', '' %}", &look).contains("no response"));
        assert_eq!(base64_decode("aGk=").unwrap(), b"hi");
    }
}
