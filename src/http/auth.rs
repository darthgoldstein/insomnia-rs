//! Digest and OAuth 2 authorization-code flows.

use super::*;

pub(crate) fn hash(alg: &str, s: &str) -> String {
    use md5::Digest as _;
    if alg.to_uppercase().starts_with("SHA-256") {
        hex(&sha2::Sha256::digest(s.as_bytes()))
    } else {
        hex(&md5::Md5::digest(s.as_bytes()))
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
) -> String {
    let ha1 = hash(alg, &format!("{user}:{realm}:{pass}"));
    let ha2 = hash(alg, &format!("{method}:{uri}"));
    if qop.is_empty() {
        hash(alg, &format!("{ha1}:{nonce}:{ha2}"))
    } else {
        hash(alg, &format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}"))
    }
}

pub fn digest_header(challenge: &str, user: &str, pass: &str, method: &str, url: &str) -> Option<String> {
    let c = parse_challenge(challenge);
    let realm = c.get("realm")?.clone();
    let nonce = c.get("nonce")?.clone();
    let alg = c.get("algorithm").cloned().unwrap_or_else(|| "MD5".into());
    let qop = c
        .get("qop")
        .map(|q| {
            if q.split(',').any(|x| x.trim() == "auth") {
                "auth".to_string()
            } else {
                q.split(',').next().unwrap_or("").trim().to_string()
            }
        })
        .unwrap_or_default();
    let after_scheme = url.split("://").nth(1).unwrap_or(url);
    let uri = after_scheme
        .find('/')
        .map(|i| after_scheme[i..].to_string())
        .unwrap_or_else(|| "/".into());
    let nc = "00000001";
    let cnonce = uuid::Uuid::new_v4().simple().to_string()[..16].to_string();
    let resp = digest_response(&alg, user, pass, &realm, &nonce, method, &uri, &qop, nc, &cnonce);
    let mut h = format!(
        "Digest username=\"{user}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", algorithm={alg}, response=\"{resp}\""
    );
    if !qop.is_empty() {
        h += &format!(", qop={qop}, nc={nc}, cnonce=\"{cnonce}\"");
    }
    if let Some(o) = c.get("opaque") {
        h += &format!(", opaque=\"{o}\"");
    }
    Some(h)
}

#[cfg(test)]
pub(crate) mod digest_tests {
    use super::*;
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
        );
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
    _tl: &mut Vec<(char, String)>,
    host: &dyn crate::platform::Host,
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
    let deadline = Instant::now() + Duration::from_secs(180);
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
