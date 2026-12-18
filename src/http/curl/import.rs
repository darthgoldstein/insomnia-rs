//! Parses a cURL command line into a request.

use super::*;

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
