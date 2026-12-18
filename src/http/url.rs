//! URL construction, cookie domains and host matching.

use super::*;

/// Build the final URL: interpolated base + enabled query params.
pub fn build_url(r: &RequestData, env: &serde_json::Value) -> String {
    let mut url = interpolate(r.url.trim(), env);
    for pp in r.path_params.iter().filter(|x| !x.value.is_empty()) {
        // replace /:name segments inside the path portion only
        let (head, tail) = match url.find(['?', '#']) {
            Some(i) => (url[..i].to_string(), url[i..].to_string()),
            None => (url.clone(), String::new()),
        };
        let (scheme_host, path) = match head.split_once("://") {
            Some((sc, rest)) => match rest.find('/') {
                Some(i) => (format!("{sc}://{}", &rest[..i]), rest[i..].to_string()),
                None => (head.clone(), String::new()),
            },
            None => match head.find('/') {
                Some(i) => (head[..i].to_string(), head[i..].to_string()),
                None => (head.clone(), String::new()),
            },
        };
        let replaced: Vec<String> = path
            .split('/')
            .map(|seg| {
                if seg.strip_prefix(':') == Some(pp.name.as_str()) {
                    pct_encode(&interpolate(&pp.value, env))
                } else {
                    seg.to_string()
                }
            })
            .collect();
        url = format!("{scheme_host}{}{tail}", replaced.join("/"));
    }
    let extra: Vec<String> = r
        .params
        .iter()
        .filter(|p| p.enabled && !p.name.is_empty())
        .map(|p| {
            format!(
                "{}={}",
                pct_encode(&interpolate(&p.name, env)),
                pct_encode(&interpolate(&p.value, env))
            )
        })
        .collect();
    let mut auth_q = None;
    if r.auth.kind == AuthKind::ApiKey && !r.auth.disabled && r.auth.c == "query" && !r.auth.a.is_empty() {
        auth_q = Some(format!(
            "{}={}",
            pct_encode(&interpolate(&r.auth.a, env)),
            pct_encode(&interpolate(&r.auth.b, env))
        ));
    }
    let extra: Vec<String> = extra.into_iter().chain(auth_q).collect();
    if !extra.is_empty() {
        let (base, frag) = match url.split_once('#') {
            Some((b, f)) => (b.to_string(), Some(f.to_string())),
            None => (url.clone(), None),
        };
        let sep = if base.contains('?') {
            if base.ends_with('?') || base.ends_with('&') {
                ""
            } else {
                "&"
            }
        } else {
            "?"
        };
        url = format!("{base}{sep}{}", extra.join("&"));
        if let Some(f) = frag {
            url = format!("{url}#{f}");
        }
    }
    if !url.is_empty() && !url.contains("://") {
        url = format!("http://{url}");
    }
    url
}

pub(crate) fn cookie_domain(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_string()
}

pub fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    auth.to_string()
}

/// Insomnia-style host pattern: `*` wildcards, optional `:port`.
pub fn host_matches(pattern: &str, host: &str) -> bool {
    let pat = pattern.trim();
    if pat.is_empty() || pat == "*" {
        return true;
    }
    fn glob(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) => glob(&p[1..], s) || (!s.is_empty() && glob(p, &s[1..])),
            (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => glob(&p[1..], &s[1..]),
            _ => false,
        }
    }
    let (hn, hp) = host.split_once(':').map(|(a, b)| (a, Some(b))).unwrap_or((host, None));
    match pat.split_once(':') {
        Some((pn, pp)) => glob(pn.as_bytes(), hn.as_bytes()) && (pp == "*" || Some(pp) == hp),
        None => glob(pat.as_bytes(), hn.as_bytes()),
    }
}

#[cfg(test)]
pub(crate) mod tls_tests {
    use super::*;
    #[test]
    fn host_patterns() {
        assert!(host_matches("*.example.com", "api.example.com"));
        assert!(!host_matches("*.example.com", "example.org"));
        assert!(host_matches("localhost:8443", "localhost:8443"));
        assert!(!host_matches("localhost:8443", "localhost:80"));
        assert_eq!(host_of("https://u:p@a.io:81/x?y"), "a.io:81");
    }
}
