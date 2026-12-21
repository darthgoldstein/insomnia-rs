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

/// Text for a filtered JSON result: strings lose their quotes, a single-item array of a string is that string.
fn unwrap_filtered(v: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(v) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(serde_json::Value::Array(a)) if a.len() == 1 => match &a[0] {
            serde_json::Value::String(s) => s.clone(),
            o => o.to_string(),
        },
        Ok(o) => o.to_string(),
        Err(_) => v.to_string(),
    }
}

/// Replace `{% response 'body', 'req_id', 'filter' %}` tags using `lookup(request_id)`.
pub fn resolve_response_tags(s: &str, lookup: &dyn Fn(&str) -> Option<Response>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{%") {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find("%}") else {
            // Never closed: keep the rest of the text exactly as written.
            rest = &rest[i..];
            break;
        };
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
                        Ok(v) => unwrap_filtered(&v),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filtered_string_loses_its_quotes() {
        assert_eq!(unwrap_filtered("\"hi\""), "hi");
    }

    fn response(body: &str, headers: Vec<(&str, &str)>) -> Response {
        Response {
            status: 200,
            body_file: None,
            sent_body: vec![],
            status_text: "OK".into(),
            headers: headers.into_iter().map(|(k, v)| (k.into(), v.into())).collect(),
            body: body.as_bytes().to_vec(),
            elapsed_ms: 1,
            size: body.len(),
            timeline: vec![],
            cookies: vec![],
            url: "https://h.test/x".into(),
            error: None,
            at: 0,
        }
    }

    fn lookup(id: &str) -> Option<Response> {
        match id {
            "req_1" => Some(response(
                r#"{"name":"ada","tags":["x"],"ids":[1,2],"one":["solo"],"n":7,"obj":{"k":true}}"#,
                vec![("X-Token", "t0k")],
            )),
            "req_text" => Some(response("plain body", vec![])),
            _ => None,
        }
    }

    fn resolve(s: &str) -> String {
        resolve_response_tags(s, &lookup)
    }

    #[test]
    fn tag_arguments_split_on_top_level_commas_and_respect_quotes() {
        assert_eq!(tag_args("'body', 'req_1', '$.a,b'"), vec!["body", "req_1", "$.a,b"]);
        assert_eq!(tag_args("\"x\", y"), vec!["x", "y"]);
        assert_eq!(tag_args(""), vec![""]);
    }

    #[test]
    fn body_and_raw_and_url_and_headers_come_from_the_response() {
        assert_eq!(resolve("{% response 'raw', 'req_text' %}"), "plain body");
        assert_eq!(resolve("{% response 'body', 'req_text' %}"), "plain body");
        assert_eq!(resolve("{% response 'url', 'req_1' %}"), "https://h.test/x");
        assert_eq!(resolve("{% response 'header', 'req_1', 'x-token' %}"), "t0k");
        assert_eq!(resolve("{% response 'header', 'req_1', 'missing' %}"), "");
    }

    #[test]
    fn a_missing_response_is_named_in_the_output() {
        assert_eq!(
            resolve("a {% response 'body', 'nope' %} b"),
            "a [no response for nope] b"
        );
    }

    #[test]
    fn json_filters_unwrap_strings_and_single_items_and_show_the_rest() {
        assert_eq!(resolve("{% response 'body', 'req_1', '$.name' %}"), "ada");
        assert_eq!(resolve("{% response 'body', 'req_1', '$.tags[0]' %}"), "x");
        assert_eq!(resolve("{% response 'body', 'req_1', '$.one' %}"), r#"["solo"]"#);
        assert_eq!(resolve("{% response 'body', 'req_1', '$.one[0]' %}"), "solo");
        assert_eq!(resolve("{% response 'body', 'req_1', '$.n' %}"), "7");
        assert_eq!(resolve("{% response 'body', 'req_1', '$.obj' %}"), r#"{"k":true}"#);
        assert_eq!(resolve("{% response 'body', 'req_1', '$.ids' %}"), "[1,2]");
        assert_eq!(resolve("{% response 'body', 'req_1', '$.absent' %}"), "[]");
    }

    #[test]
    fn a_bad_filter_or_a_non_json_body_is_reported_inline() {
        assert!(resolve("{% response 'body', 'req_1', '$!' %}").starts_with("[Unexpected"));
        assert!(resolve("{% response 'body', 'req_text', '$.a' %}").starts_with("[Response is not JSON"));
    }

    #[test]
    fn an_empty_filter_returns_the_whole_body() {
        assert_eq!(resolve("{% response 'body', 'req_text', '  ' %}"), "plain body");
    }

    #[test]
    fn base64_filters_are_decoded_before_use() {
        // "JC5uYW1l" is base64 for "$.name".
        assert_eq!(resolve("{% response 'body', 'req_1', 'b64::JC5uYW1l' %}"), "ada");
        assert_eq!(resolve("{% response 'body', 'req_1', 'b64::JC5uYW1l::extra' %}"), "ada");
    }

    #[test]
    fn unknown_tags_and_unterminated_tags_are_left_as_written() {
        assert_eq!(resolve("{% uuid %} {{ x }}"), "{% uuid %} {{ x }}");
        assert_eq!(resolve("start {% response 'body'"), "start {% response 'body'");
        assert_eq!(resolve("no tags"), "no tags");
    }

    #[test]
    fn unwrap_filtered_handles_text_that_is_not_json() {
        assert_eq!(unwrap_filtered("not json"), "not json");
        assert_eq!(unwrap_filtered("[\"a\", \"b\"]"), "[\"a\",\"b\"]");
        assert_eq!(unwrap_filtered("[3]"), "3");
    }
}
