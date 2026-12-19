//! Digest and OAuth 2 authorization-code flows.

use super::*;

/// The hash function behind a Digest `algorithm` name (RFC 2617, RFC 7616).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DigestHash {
    Md5,
    Sha256,
    Sha512_256,
}

/// Parses a Digest algorithm name such as `MD5`, `SHA-256-sess` or `SHA-512-256`.
/// Returns the hash and whether the `-sess` variant applies. Names are case-insensitive.
pub(crate) fn parse_algorithm(alg: &str) -> Option<(DigestHash, bool)> {
    let upper = alg.trim().to_ascii_uppercase();
    let (base, sess) = match upper.strip_suffix("-SESS") {
        Some(base) => (base, true),
        None => (upper.as_str(), false),
    };
    let hash = match base {
        "MD5" => DigestHash::Md5,
        "SHA-256" => DigestHash::Sha256,
        "SHA-512-256" => DigestHash::Sha512_256,
        _ => return None,
    };
    Some((hash, sess))
}

pub(crate) fn hash(alg: DigestHash, s: &str) -> String {
    use md5::Digest as _;
    match alg {
        DigestHash::Md5 => hex(&md5::Md5::digest(s.as_bytes())),
        DigestHash::Sha256 => hex(&sha2::Sha256::digest(s.as_bytes())),
        DigestHash::Sha512_256 => hex(&sha2::Sha512_256::digest(s.as_bytes())),
    }
}

pub(crate) fn parse_challenge(h: &str) -> std::collections::HashMap<String, String> {
    let body = h.trim_start()[6..].trim();
    let mut out = std::collections::HashMap::new();
    let mut rest = body;
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().trim_start_matches(',').trim().to_lowercase();
        let after = rest[eq + 1..].trim_start();
        let (val, next) = if let Some(q) = after.strip_prefix('"') {
            match q.find('"') {
                Some(e) => (q[..e].to_string(), &q[e + 1..]),
                None => (q.to_string(), ""),
            }
        } else {
            match after.find(',') {
                Some(e) => (after[..e].trim().to_string(), &after[e..]),
                None => (after.trim().to_string(), ""),
            }
        };
        out.insert(key, val);
        rest = next.trim_start().trim_start_matches(',');
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn digest_response(
    alg: &str,
    user: &str,
    pass: &str,
    realm: &str,
    nonce: &str,
    method: &str,
    uri: &str,
    qop: &str,
    nc: &str,
    cnonce: &str,
) -> Result<String, String> {
    let (h, sess) = parse_algorithm(alg).ok_or_else(|| format!("Digest algorithm {alg} is not supported"))?;
    let mut ha1 = hash(h, &format!("{user}:{realm}:{pass}"));
    if sess {
        ha1 = hash(h, &format!("{ha1}:{nonce}:{cnonce}"));
    }
    let ha2 = hash(h, &format!("{method}:{uri}"));
    Ok(if qop.is_empty() {
        hash(h, &format!("{ha1}:{nonce}:{ha2}"))
    } else {
        hash(h, &format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}"))
    })
}

/// Builds the `Authorization` value answering a Digest challenge.
/// On failure the message says why the challenge cannot be answered.
pub fn digest_header(challenge: &str, user: &str, pass: &str, method: &str, url: &str) -> Result<String, String> {
    let c = parse_challenge(challenge);
    let (Some(realm), Some(nonce)) = (c.get("realm").cloned(), c.get("nonce").cloned()) else {
        return Err("Server sent no usable Digest challenge".into());
    };
    let alg = c.get("algorithm").cloned().unwrap_or_else(|| "MD5".into());
    // The body is never hashed here, so `auth-int` alone cannot be answered.
    let qop = match c.get("qop") {
        None => String::new(),
        Some(q) if q.split(',').any(|x| x.trim() == "auth") => "auth".to_string(),
        Some(q) if q.trim().is_empty() => String::new(),
        Some(q) => return Err(format!("Digest qop {} is not supported", q.trim())),
    };
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    let uri = after_scheme
        .find('/')
        .map(|i| after_scheme[i..].to_string())
        .unwrap_or_else(|| "/".into());
    let nc = "00000001";
    let cnonce = uuid::Uuid::new_v4().simple().to_string()[..16].to_string();
    let resp = digest_response(&alg, user, pass, &realm, &nonce, method, &uri, &qop, nc, &cnonce)?;
    let mut h = format!(
        "Digest username=\"{user}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", algorithm={alg}, response=\"{resp}\""
    );
    if !qop.is_empty() {
        h += &format!(", qop={qop}, nc={nc}, cnonce=\"{cnonce}\"");
    }
    if let Some(o) = c.get("opaque") {
        h += &format!(", opaque=\"{o}\"");
    }
    Ok(h)
}

#[cfg(test)]
pub(crate) mod digest_tests {
    use super::*;
    #[test]
    fn an_unterminated_quoted_value_runs_to_the_end() {
        let c = parse_challenge(r#"Digest realm="open"#);
        assert_eq!(c.get("realm").map(String::as_str), Some("open"));
    }

    #[test]
    fn a_url_without_a_path_is_signed_for_the_root() {
        let challenge = r#"Digest realm="testrealm@host.com", qop="auth", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#;
        let header =
            digest_header(challenge, "Mufasa", "Circle Of Life", "GET", "http://host.example").expect("header");
        assert!(header.contains("uri=\"/\""), "{header}");
    }
    #[test]
    fn rfc2617_vector() {
        let r = digest_response(
            "MD5",
            "Mufasa",
            "Circle Of Life",
            "testrealm@host.com",
            "dcd98b7102dd2f0e8b11d0f600bfb0c093",
            "GET",
            "/dir/index.html",
            "auth",
            "00000001",
            "0a4f113b",
        )
        .unwrap();
        assert_eq!(r, "6629fae49393a05397450978507c4ef1");
        let c = parse_challenge("Digest realm=\"a b\", nonce=\"xyz\", qop=\"auth,auth-int\", algorithm=MD5");
        assert_eq!(c["realm"], "a b");
        assert_eq!(c["algorithm"], "MD5");
    }
}

/// Authorization-code flow: open the system browser, wait for the redirect on the loopback port, return the code.
/// `o`: [token_url, client_id, client_secret, scope, grant, authorize_url, redirect_url]
pub(crate) fn authorize_in_browser(
    o: &[String; 7],
    tl: &mut Vec<(char, String)>,
    host: &dyn crate::platform::Host,
) -> Result<String, String> {
    authorize_within(o, tl, host, Duration::from_secs(180))
}

/// `authorize_in_browser` with the time allowed for the browser to answer.
fn authorize_within(
    o: &[String; 7],
    _tl: &mut Vec<(char, String)>,
    host: &dyn crate::platform::Host,
    wait: Duration,
) -> Result<String, String> {
    use std::io::{Read, Write};
    let redirect = o[6].trim();
    if redirect.is_empty() || o[5].trim().is_empty() {
        return Err("set both the Authorization URL and the Redirect URL".into());
    }
    let hostport = host_of(redirect);
    let state = uuid::Uuid::new_v4().simple().to_string();
    let url = format!(
        "{}{}response_type=code&client_id={}&redirect_uri={}&scope={}&state={}",
        o[5].trim(),
        if o[5].contains('?') { "&" } else { "?" },
        pct_encode(&o[1]),
        pct_encode(redirect),
        pct_encode(&o[3]),
        state
    );
    let listener = std::net::TcpListener::bind(&hostport).map_err(|e| format!("cannot listen on {hostport}: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    host.browse(&url)
        .map_err(|e| format!("could not open the browser: {e}"))?;
    let deadline = Instant::now() + wait;
    loop {
        match listener.accept() {
            Ok((mut s, _)) => {
                s.set_nonblocking(false).ok();
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let line = req.lines().next().unwrap_or("");
                let target = line.split_whitespace().nth(1).unwrap_or("");
                let q = target.split_once('?').map(|x| x.1).unwrap_or("");
                let get = |k: &str| {
                    q.split('&')
                        .filter_map(|kv| kv.split_once('='))
                        .find(|(a, _)| *a == k)
                        .map(|(_, v)| pct_decode(v))
                };
                let body = "<html><body style=\"font-family:sans-serif\"><h3>Authorization complete</h3>You can close this window and return to insomnia-rs.</body></html>";
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                if let Some(e) = get("error") {
                    return Err(format!(
                        "authorization failed: {e} {}",
                        get("error_description").unwrap_or_default()
                    ));
                }
                if let Some(code) = get("code") {
                    if get("state").map(|s| s == state).unwrap_or(true) {
                        return Ok(code);
                    }
                    return Err("state mismatch in redirect".into());
                }
                // favicon or other stray request: keep waiting
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() > deadline {
                    return Err("timed out waiting for the browser authorization".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(test)]
pub(crate) mod authcode_tests {
    use super::*;

    fn flow(redirect: String, auth_url: &str) -> [String; 7] {
        [
            "http://t/token".into(),
            "cid".into(),
            "sec".into(),
            "read".into(),
            "authorization_code".into(),
            auth_url.into(),
            redirect,
        ]
    }

    /// Connect to the loopback port `port`, send one request line, and return what the server answered.
    fn browser_hits(port: u16, target: &str) -> std::thread::JoinHandle<String> {
        use std::io::{Read, Write};
        let target = target.to_string();
        std::thread::spawn(move || {
            // The listener may not be bound yet (slow builds under coverage), so retry instead of sleeping a fixed time.
            let connected = (0..200).find_map(|_| {
                std::net::TcpStream::connect(("127.0.0.1", port)).ok().or_else(|| {
                    std::thread::sleep(Duration::from_millis(50));
                    None
                })
            });
            let Some(mut c) = connected else { return String::new() };
            write!(c, "GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).ok();
            out
        })
    }

    fn free_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    #[test]
    fn the_provider_error_is_returned_with_its_description() {
        let port = free_port();
        let h = browser_hits(port, "/cb?error=access_denied&error_description=no%20way");
        let o = flow(format!("http://127.0.0.1:{port}/cb"), "http://auth.example/a");
        let err = authorize_in_browser(&o, &mut vec![], &crate::platform::testing::Recorder::default()).unwrap_err();
        assert_eq!(err, "authorization failed: access_denied no way");
        assert!(h.join().unwrap().contains("Authorization complete"));
    }

    #[test]
    fn a_redirect_with_the_wrong_state_is_refused() {
        let port = free_port();
        let h = browser_hits(port, "/cb?code=c&state=not-the-one-we-sent");
        let o = flow(format!("http://127.0.0.1:{port}/cb"), "http://auth.example/a?x=1");
        let err = authorize_in_browser(&o, &mut vec![], &crate::platform::testing::Recorder::default()).unwrap_err();
        assert_eq!(err, "state mismatch in redirect");
        h.join().unwrap();
    }

    #[test]
    fn no_browser_is_reported_before_listening_for_the_redirect() {
        let port = free_port();
        let o = flow(format!("http://127.0.0.1:{port}/cb"), "http://auth.example/a");
        let host = crate::platform::testing::Recorder {
            fail_browse: true,
            ..Default::default()
        };
        let err = authorize_in_browser(&o, &mut vec![], &host).unwrap_err();
        assert_eq!(err, "could not open the browser: no browser");
    }

    #[test]
    fn a_redirect_port_that_is_already_in_use_is_reported() {
        let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = busy.local_addr().unwrap().port();
        let o = flow(format!("http://127.0.0.1:{port}/cb"), "http://auth.example/a");
        let err = authorize_in_browser(&o, &mut vec![], &crate::platform::testing::Recorder::default()).unwrap_err();
        assert!(err.starts_with("cannot listen on"), "{err}");
    }

    #[test]
    fn a_browser_that_never_answers_times_out() {
        let port = free_port();
        let o = flow(format!("http://127.0.0.1:{port}/cb"), "http://auth.example/a");
        let err = authorize_within(
            &o,
            &mut vec![],
            &crate::platform::testing::Recorder::default(),
            Duration::from_millis(200),
        )
        .unwrap_err();
        assert_eq!(err, "timed out waiting for the browser authorization");
    }

    #[test]
    fn the_authorization_url_and_redirect_are_both_required() {
        let o = flow(String::new(), "http://auth.example/a");
        let host = crate::platform::testing::Recorder::default();
        assert_eq!(
            authorize_in_browser(&o, &mut vec![], &host).unwrap_err(),
            "set both the Authorization URL and the Redirect URL"
        );
        let o = flow("http://127.0.0.1:9/cb".into(), "  ");
        assert!(authorize_in_browser(&o, &mut vec![], &host).is_err());
    }
    #[test]
    fn browser_redirect_yields_code() {
        use std::io::{Read, Write};
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let h = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(c, "GET /favicon.ico HTTP/1.1\r\n\r\n").unwrap();
            drop(c);
            std::thread::sleep(Duration::from_millis(200));
            let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(c, "GET /cb?code=ab%20c HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).ok();
            out
        });
        let o: [String; 7] = [
            "http://t/token".into(),
            "cid".into(),
            "sec".into(),
            "read".into(),
            "authorization_code".into(),
            "http://auth.example/authorize".into(),
            format!("http://127.0.0.1:{port}/cb"),
        ];
        let code = authorize_in_browser(&o, &mut vec![], &crate::platform::testing::Recorder::default()).unwrap();
        assert_eq!(code, "ab c");
        assert!(h.join().unwrap().contains("Authorization complete"));
    }

    #[test]
    fn decodes() {
        assert_eq!(pct_decode("a%20b%2Fc+d"), "a b/c d");
        assert_eq!(pct_decode("100%"), "100%");
    }
}

#[cfg(test)]
mod qop_tests {
    use super::*;

    #[test]
    fn a_challenge_without_qop_is_answered_without_one() {
        let h = digest_header(r#"Digest realm="r", nonce="n""#, "u", "p", "GET", "http://h/x").expect("answered");
        assert!(!h.contains("qop="), "{h}");
    }
}
