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

#[cfg(test)]
mod tests {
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

    fn req(url: &str) -> RequestData {
        RequestData {
            url: url.into(),
            ..RequestData::default()
        }
    }

    #[test]
    fn path_params_are_filled_before_a_query_and_fragment() {
        let mut r = req("https://h.test/users/:id/posts/:id?x=1#top");
        r.path_params = vec![pair("id", "a b", true)];
        assert_eq!(
            build_url(&r, &serde_json::json!({})),
            "https://h.test/users/a%20b/posts/a%20b?x=1#top"
        );
    }

    #[test]
    fn path_params_work_without_a_scheme() {
        let mut r = req("h.test/users/:id");
        r.path_params = vec![pair("id", "7", true)];
        assert_eq!(build_url(&r, &serde_json::json!({})), "http://h.test/users/7");
    }

    #[test]
    fn path_params_leave_urls_without_a_path_alone() {
        let mut r = req("https://h.test");
        r.path_params = vec![pair("id", "7", true)];
        assert_eq!(build_url(&r, &serde_json::json!({})), "https://h.test");

        let mut bare = req("h.test");
        bare.path_params = vec![pair("id", "7", true)];
        assert_eq!(build_url(&bare, &serde_json::json!({})), "http://h.test");
    }

    #[test]
    fn path_params_with_no_matching_segment_change_nothing() {
        let mut r = req("https://h.test/a/b");
        r.path_params = vec![pair("id", "7", true)];
        assert_eq!(build_url(&r, &serde_json::json!({})), "https://h.test/a/b");
    }

    #[test]
    fn path_params_with_an_empty_value_are_ignored() {
        let mut r = req("https://h.test/users/:id");
        r.path_params = vec![pair("id", "", true)];
        assert_eq!(build_url(&r, &serde_json::json!({})), "https://h.test/users/:id");
    }

    #[test]
    fn query_params_respect_existing_separators_and_keep_the_fragment_last() {
        let mut r = req("https://h.test/x?a=1#frag");
        r.params = vec![pair("b", "2", true), pair("c", "3", false), pair("", "x", true)];
        assert_eq!(build_url(&r, &serde_json::json!({})), "https://h.test/x?a=1&b=2#frag");

        let mut ends_q = req("https://h.test/x?");
        ends_q.params = vec![pair("b", "2", true)];
        assert_eq!(build_url(&ends_q, &serde_json::json!({})), "https://h.test/x?b=2");

        let mut ends_amp = req("https://h.test/x?a=1&");
        ends_amp.params = vec![pair("b", "2", true)];
        assert_eq!(build_url(&ends_amp, &serde_json::json!({})), "https://h.test/x?a=1&b=2");

        let mut frag_only = req("https://h.test/x#only");
        frag_only.params = vec![pair("b", "2", true)];
        assert_eq!(
            build_url(&frag_only, &serde_json::json!({})),
            "https://h.test/x?b=2#only"
        );
    }

    #[test]
    fn api_key_in_the_query_is_added_only_when_enabled_and_named() {
        let key = |disabled: bool, place: &str, name: &str| {
            let mut r = req("https://h.test/x");
            r.auth = Auth {
                kind: AuthKind::ApiKey,
                a: name.into(),
                b: "sec ret".into(),
                c: place.into(),
                disabled,
                ..Auth::default()
            };
            build_url(&r, &serde_json::json!({}))
        };
        assert_eq!(key(false, "query", "api key"), "https://h.test/x?api%20key=sec%20ret");
        assert_eq!(key(true, "query", "k"), "https://h.test/x");
        assert_eq!(key(false, "header", "k"), "https://h.test/x");
        assert_eq!(key(false, "query", ""), "https://h.test/x");
    }

    #[test]
    fn variables_are_interpolated_in_url_names_and_values() {
        let env = serde_json::json!({"host": "h.test", "k": "v"});
        let mut r = req(" https://{{ host }}/x ");
        r.params = vec![pair("{{ k }}", "{{ k }}", true)];
        assert_eq!(build_url(&r, &env), "https://h.test/x?v=v");
    }

    #[test]
    fn an_empty_url_stays_empty() {
        assert_eq!(build_url(&req(""), &serde_json::json!({})), "");
    }
}
