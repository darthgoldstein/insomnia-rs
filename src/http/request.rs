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
        PreparedBody::None | PreparedBody::Multipart(_) => String::new(),
        PreparedBody::Raw(s) => s.clone(),
        PreparedBody::Form(f) => f
            .iter()
            .map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v)))
            .collect::<Vec<_>>()
            .join("&"),
    }
}
