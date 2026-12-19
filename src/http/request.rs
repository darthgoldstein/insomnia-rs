//! Turning a saved request into a prepared one: headers, body, auth and variables.

use super::*;

pub fn prepare(r: &RequestData, env: &serde_json::Value) -> Prepared {
    let mut headers: Vec<(String, String)> = r
        .headers
        .iter()
        .filter(|h| h.enabled && !h.name.is_empty())
        .map(|h| (interpolate(&h.name, env), interpolate(&h.value, env)))
        .collect();

    let has = |headers: &Vec<(String, String)>, n: &str| headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(n));

    let body = match r.body_kind {
        BodyKind::None => PreparedBody::None,
        BodyKind::FormUrlEncoded => PreparedBody::Form(
            r.body_form
                .iter()
                .filter(|p| p.enabled && !p.name.is_empty())
                .map(|p| (interpolate(&p.name, env), interpolate(&p.value, env)))
                .collect(),
        ),
        BodyKind::Multipart => PreparedBody::Multipart(
            r.body_form
                .iter()
                .filter(|p| p.enabled && !p.name.is_empty())
                .map(|p| (interpolate(&p.name, env), interpolate(&p.value, env)))
                .collect(),
        ),
        BodyKind::File => PreparedBody::File(interpolate(&r.body_text, env)),
        BodyKind::Graphql => {
            let vars: serde_json::Value =
                serde_json::from_str(&interpolate(&r.body_vars, env)).unwrap_or(serde_json::Value::Null);
            let mut o = serde_json::Map::new();
            o.insert(
                "query".into(),
                serde_json::Value::String(interpolate(&r.body_text, env)),
            );
            if !vars.is_null() {
                o.insert("variables".into(), vars);
            }
            PreparedBody::Raw(serde_json::Value::Object(o).to_string())
        }
        _ => PreparedBody::Raw(interpolate(&r.body_text, env)),
    };
    if let (Some(ct), true) = (r.body_kind.content_type(), r.body_kind != BodyKind::Multipart)
        && !has(&headers, "content-type")
    {
        headers.push(("Content-Type".into(), ct.into()));
    }

    if !r.auth.disabled {
        match r.auth.kind {
            AuthKind::Basic => {
                let u = interpolate(&r.auth.a, env);
                let p = interpolate(&r.auth.b, env);
                headers.push((
                    "Authorization".into(),
                    format!("Basic {}", base64(format!("{u}:{p}").as_bytes())),
                ));
            }
            AuthKind::Bearer => {
                let prefix = if r.auth.c.is_empty() {
                    "Bearer".to_string()
                } else {
                    interpolate(&r.auth.c, env)
                };
                headers.push((
                    "Authorization".into(),
                    format!("{} {}", prefix, interpolate(&r.auth.b, env)).trim().to_string(),
                ));
            }
            AuthKind::ApiKey if r.auth.c != "query" && !r.auth.a.is_empty() => {
                headers.push((interpolate(&r.auth.a, env), interpolate(&r.auth.b, env)));
            }
            _ => {}
        }
    }

    let digest = if !r.auth.disabled && r.auth.kind == AuthKind::Digest {
        Some((interpolate(&r.auth.a, env), interpolate(&r.auth.b, env)))
    } else {
        None
    };
    let oauth = if !r.auth.disabled && r.auth.kind == AuthKind::OAuth2 {
        let i = |x: &str| interpolate(x, env);
        Some([
            i(&r.auth.a),
            i(&r.auth.b),
            i(&r.auth.c),
            i(&r.auth.d),
            if r.auth.g.is_empty() {
                "client_credentials".into()
            } else {
                r.auth.g.clone()
            },
            i(&r.auth.e),
            i(&r.auth.f),
        ])
    } else {
        None
    };
    Prepared {
        method: r.method.to_uppercase(),
        url: build_url(r, env),
        headers,
        body,
        digest,
        oauth,
    }
}

/// Body of a prepared request as text (multipart is not representable and yields "").
pub fn body_text(b: &PreparedBody) -> String {
    match b {
        PreparedBody::None | PreparedBody::Multipart(_) | PreparedBody::File(_) => String::new(),
        PreparedBody::Raw(s) => s.clone(),
        PreparedBody::Form(f) => f
            .iter()
            .map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v)))
            .collect::<Vec<_>>()
            .join("&"),
    }
}

#[cfg(test)]
mod request_body_tests {
    use super::*;

    fn pair(name: &str, value: &str, enabled: bool) -> Pair {
        Pair {
            id: name.into(),
            name: name.into(),
            value: value.into(),
            enabled,
            description: String::new(),
        }
    }

    fn header<'a>(p: &'a Prepared, name: &str) -> Option<&'a str> {
        p.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn with_body(kind: BodyKind) -> RequestData {
        RequestData {
            method: "POST".into(),
            url: "https://h.test/x".into(),
            body_kind: kind,
            ..RequestData::default()
        }
    }

    #[test]
    fn form_fields_skip_disabled_and_unnamed_rows_and_interpolate() {
        let env = serde_json::json!({"who": "ada"});
        let mut r = with_body(BodyKind::FormUrlEncoded);
        r.body_form = vec![
            pair("user", "{{ who }}", true),
            pair("off", "x", false),
            pair("", "unnamed", true),
        ];
        let p = prepare(&r, &env);
        assert!(matches!(&p.body, PreparedBody::Form(f) if f == &vec![("user".to_string(), "ada".to_string())]));
        assert_eq!(body_text(&p.body), "user=ada");
        assert_eq!(header(&p, "content-type"), Some("application/x-www-form-urlencoded"));
    }

    #[test]
    fn form_text_encodes_keys_and_values() {
        let body = PreparedBody::Form(vec![("a b".into(), "c&d".into()), ("e".into(), "f".into())]);
        assert_eq!(body_text(&body), "a%20b=c%26d&e=f");
    }

    #[test]
    fn multipart_keeps_its_fields_but_sets_no_content_type() {
        let mut r = with_body(BodyKind::Multipart);
        r.body_form = vec![pair("file", "contents", true), pair("off", "x", false)];
        let p = prepare(&r, &serde_json::json!({}));
        assert!(matches!(&p.body, PreparedBody::Multipart(f) if f.len() == 1));
        assert_eq!(body_text(&p.body), "", "multipart has no text form");
        assert_eq!(
            header(&p, "content-type"),
            None,
            "the multipart boundary is set by the sender"
        );
    }

    #[test]
    fn graphql_sends_the_query_and_only_valid_variables() {
        let env = serde_json::json!({"id": "7"});
        let mut r = with_body(BodyKind::Graphql);
        r.body_text = "query { user(id: 1) }".into();
        r.body_vars = "{\"id\": \"{{ id }}\"}".into();
        let p = prepare(&r, &env);
        let sent: serde_json::Value = serde_json::from_str(&body_text(&p.body)).unwrap();
        assert_eq!(sent["query"], "query { user(id: 1) }");
        assert_eq!(sent["variables"]["id"], "7");

        r.body_vars = "not json".into();
        let p = prepare(&r, &env);
        let sent: serde_json::Value = serde_json::from_str(&body_text(&p.body)).unwrap();
        assert!(sent.get("variables").is_none(), "invalid variables are dropped");
    }

    #[test]
    fn raw_and_empty_bodies_are_kept_as_written() {
        let mut r = with_body(BodyKind::Json);
        r.body_text = "{\"a\": \"{{ x }}\"}".into();
        let p = prepare(&r, &serde_json::json!({"x": 1}));
        assert_eq!(body_text(&p.body), "{\"a\": \"1\"}");
        assert_eq!(
            body_text(&prepare(&with_body(BodyKind::None), &serde_json::json!({})).body),
            ""
        );
    }
}
