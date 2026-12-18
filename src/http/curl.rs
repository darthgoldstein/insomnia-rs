//! Converting requests to and from cURL commands.

use super::*;

pub(crate) fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn to_curl(p: &Prepared) -> String {
    let mut parts = vec!["curl".to_string()];
    if p.method != "GET" {
        parts.push(format!("--request {}", p.method));
    }
    parts.push(format!("--url {}", shell_quote(&p.url)));
    for (k, v) in &p.headers {
        parts.push(format!("--header {}", shell_quote(&format!("{k}: {v}"))));
    }
    match &p.body {
        PreparedBody::None => {}
        PreparedBody::Raw(s) => parts.push(format!("--data {}", shell_quote(s))),
        PreparedBody::Form(f) => {
            for (k, v) in f {
                parts.push(format!("--data-urlencode {}", shell_quote(&format!("{k}={v}"))));
            }
        }
        PreparedBody::Multipart(f) => {
            for (k, v) in f {
                parts.push(format!("--form {}", shell_quote(&format!("{k}={v}"))));
            }
        }
    }
    parts.join(" \\\n  ")
}

pub(crate) fn shell_split(s: &str) -> Vec<String> {
    let s = s.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut out = vec![];
    let mut cur = String::new();
    let mut in_tok = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_tok = true;
                for c2 in chars.by_ref() {
                    if c2 == '\'' {
                        break;
                    }
                    cur.push(c2);
                }
            }
            '"' => {
                in_tok = true;
                while let Some(c2) = chars.next() {
                    if c2 == '"' {
                        break;
                    }
                    if c2 == '\\' {
                        if let Some(n) = chars.next() {
                            if n == '"' || n == '\\' || n == '$' || n == '`' {
                                cur.push(n);
                            } else {
                                cur.push('\\');
                                cur.push(n);
                            }
                        }
                    } else {
                        cur.push(c2);
                    }
                }
            }
            '\\' => {
                in_tok = true;
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c.is_whitespace() => {
                if in_tok {
                    out.push(std::mem::take(&mut cur));
                    in_tok = false;
                }
            }
            c => {
                in_tok = true;
                cur.push(c);
            }
        }
    }
    if in_tok {
        out.push(cur);
    }
    out
}

/// Parse a curl command line into a request. Returns None if it is not curl.
pub fn from_curl(cmd: &str) -> Option<RequestData> {
    let toks = shell_split(cmd.trim());
    if toks.first().map(|s| s.as_str()) != Some("curl") {
        return None;
    }
    let mut r = RequestData::default();
    let mut data: Vec<String> = vec![];
    let mut form: Vec<Pair> = vec![];
    let mut method_set = false;
    let mut i = 1;
    while i < toks.len() {
        let t = toks[i].as_str();
        let mut next = || {
            i += 1;
            toks.get(i).cloned().unwrap_or_default()
        };
        match t {
            "-X" | "--request" => {
                r.method = next().to_uppercase();
                method_set = true;
            }
            "--url" => r.url = next(),
            "-H" | "--header" => {
                let h = next();
                if let Some((k, v)) = h.split_once(':') {
                    r.headers.push(Pair::new(k.trim(), v.trim()));
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" | "--data-urlencode" => {
                data.push(next());
            }
            "-F" | "--form" => {
                let f = next();
                if let Some((k, v)) = f.split_once('=') {
                    form.push(Pair::new(k, v));
                }
            }
            "-u" | "--user" => {
                let u = next();
                let (a, b) = u.split_once(':').unwrap_or((&u, ""));
                r.auth = Auth {
                    kind: AuthKind::Basic,
                    a: a.into(),
                    b: b.into(),
                    c: "Bearer".into(),
                    disabled: false,
                    ..Default::default()
                };
            }
            "-I" | "--head" => {
                r.method = "HEAD".into();
                method_set = true;
            }
            "-A" | "--user-agent" => {
                let v = next();
                r.headers.push(Pair::new("User-Agent", &v));
            }
            "-b" | "--cookie" => {
                let v = next();
                r.headers.push(Pair::new("Cookie", &v));
            }
            "-e" | "--referer" => {
                let v = next();
                r.headers.push(Pair::new("Referer", &v));
            }
            "-L" | "--location" | "-s" | "--silent" | "-k" | "--insecure" | "-v" | "--verbose" | "-i" | "--include"
            | "--compressed" | "-S" | "--show-error" | "-f" | "--fail" | "-g" | "--globoff" => {}
            "-o" | "--output" | "-m" | "--max-time" | "--connect-timeout" | "-w" | "--write-out" => {
                next();
            }
            s if s.starts_with('-') => {}
            s => {
                if r.url.is_empty() {
                    r.url = s.to_string();
                }
            }
        }
        i += 1;
    }
    let ct = r
        .headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case("content-type"))
        .map(|h| h.value.to_lowercase());
    if !form.is_empty() {
        r.body_kind = BodyKind::Multipart;
        r.body_form = form;
        if !method_set {
            r.method = "POST".into();
        }
    } else if !data.is_empty() {
        if !method_set {
            r.method = "POST".into();
        }
        match ct.as_deref() {
            Some(c) if c.contains("json") => {
                r.body_kind = BodyKind::Json;
                r.body_text = data.join("&");
                r.headers.retain(|h| !h.name.eq_ignore_ascii_case("content-type"));
            }
            Some(c) if c.contains("x-www-form-urlencoded") => {
                r.body_kind = BodyKind::FormUrlEncoded;
                for d in data.iter().flat_map(|d| d.split('&')) {
                    let (k, v) = d.split_once('=').unwrap_or((d, ""));
                    r.body_form.push(Pair::new(k, v));
                }
                r.headers.retain(|h| !h.name.eq_ignore_ascii_case("content-type"));
            }
            Some(c) if c.contains("xml") => {
                r.body_kind = BodyKind::Xml;
                r.body_text = data.join("&");
                r.headers.retain(|h| !h.name.eq_ignore_ascii_case("content-type"));
            }
            None => {
                let joined = data.join("&");
                if joined.trim_start().starts_with('{') || joined.trim_start().starts_with('[') {
                    r.body_kind = BodyKind::Json;
                } else {
                    r.body_kind = BodyKind::FormUrlEncoded;
                    for d in joined.split('&') {
                        let (k, v) = d.split_once('=').unwrap_or((d, ""));
                        r.body_form.push(Pair::new(k, v));
                    }
                }
                if r.body_kind == BodyKind::Json {
                    r.body_text = joined;
                }
            }
            _ => {
                r.body_kind = BodyKind::Text;
                r.body_text = data.join("&");
            }
        }
    }
    if let Some((base, q)) = r.url.clone().split_once('?') {
        r.url = base.to_string();
        for kv in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            r.params.push(Pair::new(k, v));
        }
    }
    Some(r)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn curl_roundtrip() {
        let r =
            from_curl("curl -X POST 'https://x.io/a?b=1' -H 'Content-Type: application/json' -d '{\"a\":1}'").unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.url, "https://x.io/a");
        assert_eq!(r.params.len(), 1);
        assert_eq!(r.body_kind, BodyKind::Json);
        let p = prepare(&r, &serde_json::json!({}));
        assert_eq!(p.url, "https://x.io/a?b=1");
        assert!(to_curl(&p).contains("--request POST"));
    }

    #[test]
    fn b64() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"a"), "YQ==");
    }
}

#[cfg(test)]
pub(crate) mod curl_import_tests {
    use super::*;

    fn header(r: &RequestData, name: &str) -> Option<String> {
        r.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.clone())
    }

    #[test]
    fn only_curl_commands_are_imported() {
        assert!(from_curl("wget https://a.test").is_none());
        assert!(from_curl("").is_none());
    }

    #[test]
    fn method_url_query_and_basic_auth_are_read() {
        let r = from_curl("curl -X put --url 'https://a.test/x?q=1&flag' -H 'Accept: json' -u user:pw -H noColon")
            .expect("curl");
        assert_eq!(r.method, "PUT");
        assert_eq!(r.url, "https://a.test/x");
        assert_eq!(r.params.len(), 2);
        assert_eq!((r.params[0].name.as_str(), r.params[0].value.as_str()), ("q", "1"));
        assert_eq!(r.params[1].name, "flag");
        assert_eq!(header(&r, "accept").as_deref(), Some("json"));
        assert_eq!(r.headers.len(), 1, "a header without a colon is dropped");
        assert_eq!(r.auth.kind, AuthKind::Basic);
        assert_eq!((r.auth.a.as_str(), r.auth.b.as_str()), ("user", "pw"));
    }

    #[test]
    fn basic_auth_without_a_password_and_head_requests() {
        let r = from_curl("curl -u onlyuser https://a.test").expect("curl");
        assert_eq!(r.auth.a, "onlyuser");
        assert_eq!(r.auth.b, "");
        let r = from_curl("curl -I https://a.test").expect("curl");
        assert_eq!(r.method, "HEAD");
    }

    #[test]
    fn convenience_headers_and_ignored_flags() {
        let r = from_curl(
            "curl -A agent -b 'sid=1' -e https://ref.test -o out.bin -m 3 -w '%{http_code}' -L -s -k -v -i --compressed -S -f -g https://h.test",
        )
        .expect("curl");
        assert_eq!(header(&r, "user-agent").as_deref(), Some("agent"));
        assert_eq!(header(&r, "cookie").as_deref(), Some("sid=1"));
        assert_eq!(header(&r, "referer").as_deref(), Some("https://ref.test"));
        assert_eq!(
            r.url, "https://h.test",
            "flag values are consumed, not taken as the URL"
        );
        assert_eq!(r.method, "GET");
    }

    #[test]
    fn multipart_form_fields_switch_to_post() {
        let r = from_curl("curl -F name=bob -F bad --form 'empty=' https://h.test").expect("curl");
        assert_eq!(r.body_kind, BodyKind::Multipart);
        assert_eq!(r.method, "POST");
        assert_eq!(r.body_form.len(), 2, "a form field without '=' is dropped");
        assert_eq!(r.body_form[0].name, "name");
        assert_eq!(r.body_form[1].value, "");
    }

    #[test]
    fn json_body_keeps_content_type_out_of_the_headers() {
        let r = from_curl("curl -H 'Content-Type: application/json' -H 'X-A: 1' --data-raw '{\"a\":1}' https://h.test")
            .expect("curl");
        assert_eq!(r.method, "POST");
        assert_eq!(r.body_kind, BodyKind::Json);
        assert_eq!(r.body_text, "{\"a\":1}");
        assert!(header(&r, "content-type").is_none());
        assert_eq!(header(&r, "x-a").as_deref(), Some("1"));
    }

    #[test]
    fn urlencoded_body_is_split_into_fields() {
        let r = from_curl(
            "curl -X PATCH -H 'content-type: application/x-www-form-urlencoded' -d 'a=1&b=2&c' https://h.test",
        )
        .expect("curl");
        assert_eq!(r.method, "PATCH", "an explicit method is kept");
        assert_eq!(r.body_kind, BodyKind::FormUrlEncoded);
        assert_eq!(r.body_form.len(), 3);
        assert_eq!(r.body_form[2].value, "");
        assert!(header(&r, "content-type").is_none());
    }

    #[test]
    fn xml_and_other_content_types() {
        let r = from_curl("curl -H 'Content-Type: text/xml' -d '<x/>' https://h.test").expect("curl");
        assert_eq!(r.body_kind, BodyKind::Xml);
        assert_eq!(r.body_text, "<x/>");
        let r = from_curl("curl -H 'Content-Type: text/plain' -d hi https://h.test").expect("curl");
        assert_eq!(r.body_kind, BodyKind::Text);
        assert_eq!(r.body_text, "hi");
    }

    #[test]
    fn untyped_data_is_guessed_from_its_shape() {
        let r = from_curl("curl -d '[1,2]' -d '' https://h.test").expect("curl");
        assert_eq!(r.body_kind, BodyKind::Json);
        assert!(r.body_text.starts_with('['));
        let r = from_curl("curl -d a=1 -d b=2 https://h.test").expect("curl");
        assert_eq!(r.body_kind, BodyKind::FormUrlEncoded);
        assert_eq!(r.body_form.len(), 2);
    }

    #[test]
    fn shell_quoting_is_understood() {
        assert_eq!(shell_split(r#"a 'b c' "d e" f\ g"#), vec!["a", "b c", "d e", "f g"]);
        assert_eq!(shell_split(r#""say \"hi\" \$x \\ \q""#), vec![r#"say "hi" $x \ \q"#]);
        assert_eq!(shell_split("one \\\ntwo\tthree\n"), vec!["one", "two", "three"]);
        assert_eq!(shell_split("  "), Vec::<String>::new());
        assert_eq!(shell_split("''"), vec![""]);
        assert_eq!(shell_split("trailing\\"), vec!["trailing"]);
    }

    #[test]
    fn to_curl_round_trips_through_from_curl() {
        let p = Prepared {
            method: "POST".into(),
            url: "https://h.test/x".into(),
            headers: vec![("X-A".into(), "1".into())],
            body: PreparedBody::Raw("{\"a\":1}".into()),
            digest: None,
            oauth: None,
        };
        let cmd = to_curl(&p);
        let back = from_curl(&cmd).expect("own output must parse");
        assert_eq!(back.url, "https://h.test/x");
        assert_eq!(header(&back, "x-a").as_deref(), Some("1"));
        assert_eq!(back.body_text, "{\"a\":1}");
    }
}
