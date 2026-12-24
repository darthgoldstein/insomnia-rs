//! Sends a prepared request on a worker thread and records the timeline.

use super::*;

type Timeline = Vec<(char, String)>;

pub fn send(
    mut p: Prepared,
    settings: &Settings,
    jar: Vec<Cookie>,
    follow: bool,
    tls: Tls,
    host: &dyn crate::platform::Host,
) -> Response {
    let mut res = Response {
        url: p.url.clone(),
        at: now_secs(),
        sent_body: match &p.body {
            PreparedBody::File(path) => format!("<file {path}>").into_bytes(),
            other => body_text(other).into_bytes(),
        },
        ..Default::default()
    };
    let tl = &mut res.timeline;
    tl.push(('*', format!("Preparing request to {}", p.url)));
    tl.push((
        '*',
        format!(
            "Using {} (timeout {}s, follow redirects: {})",
            settings.user_agent, settings.timeout_secs, follow
        ),
    ));
    if tls.skip_verify {
        tl.push(('*', "Server certificate is not verified for this request".into()));
    }
    let client = match build_client(settings, follow, &tls, tl) {
        Ok(c) => c,
        Err(e) => {
            res.error = Some(e);
            return res;
        }
    };
    if let Some(o) = p.oauth.clone() {
        match fetch_oauth_token(&client, &o, tl, host) {
            Ok(t) => p.headers.push(("Authorization".into(), format!("Bearer {t}"))),
            Err(e) => {
                res.error = Some(format!("OAuth 2: {e}"));
                return res;
            }
        }
    }
    if let Some((u, pw)) = p.digest.clone() {
        answer_digest(&client, &mut p, &u, &pw, tl);
    }

    let method = reqwest::Method::from_bytes(p.method.as_bytes()).unwrap_or(reqwest::Method::GET);
    let mut rb = client.request(method, &p.url);
    tl.push(('>', format!("{} {}", p.method, p.url)));
    for (k, v) in &p.headers {
        rb = rb.header(k.as_str(), v.as_str());
        tl.push(('>', format!("{k}: {v}")));
    }
    if settings.send_cookies {
        rb = attach_cookies(rb, &p, &jar, tl);
    }
    let rb = match attach_body(rb, p.body, tl) {
        Ok(rb) => rb,
        Err(e) => {
            res.error = Some(e);
            return res;
        }
    };

    let start = Instant::now();
    match rb.send() {
        Ok(r) => record_response(&mut res, r, start),
        Err(e) => {
            res.elapsed_ms = start.elapsed().as_millis();
            let mut msg = e.to_string();
            let mut src = std::error::Error::source(&e);
            while let Some(s) = src {
                msg.push_str(&format!(": {s}"));
                src = s.source();
            }
            res.timeline.push(('*', format!("Error: {msg}")));
            res.error = Some(msg);
        }
    }
    res
}

/// The HTTP client for one send: proxy, CA and client certificates, timeout, certificate checking and redirects.
fn build_client(
    settings: &Settings,
    follow: bool,
    tls: &Tls,
    tl: &mut Timeline,
) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder();
    if !settings.proxy.trim().is_empty() {
        match reqwest::Proxy::all(settings.proxy.trim()) {
            Ok(px) => {
                let px = if settings.no_proxy.trim().is_empty() {
                    px
                } else {
                    px.no_proxy(reqwest::NoProxy::from_string(settings.no_proxy.trim()))
                };
                builder = builder.proxy(px);
                tl.push(('*', format!("Using proxy {}", settings.proxy.trim())));
            }
            Err(e) => tl.push(('*', format!("Ignoring invalid proxy: {e}"))),
        }
    }
    if !tls.ca.trim().is_empty() {
        match std::fs::read(tls.ca.trim())
            .map_err(|e| e.to_string())
            .and_then(|b| reqwest::Certificate::from_pem(&b).map_err(|e| e.to_string()))
        {
            Ok(c) => {
                builder = builder.add_root_certificate(c);
                tl.push(('*', format!("Using CA certificate {}", tls.ca.trim())));
            }
            Err(e) => tl.push(('*', format!("Could not load CA certificate: {e}"))),
        }
    }
    if let Some((crt, key)) = &tls.client {
        let pem = std::fs::read(crt).and_then(|mut c| {
            std::fs::read(key).map(|k| {
                c.push(b'\n');
                c.extend(k);
                c
            })
        });
        match pem
            .map_err(|e| e.to_string())
            .and_then(|b| reqwest::Identity::from_pem(&b).map_err(|e| e.to_string()))
        {
            Ok(id) => {
                builder = builder.identity(id);
                tl.push(('*', format!("Using client certificate {crt}")));
            }
            Err(e) => tl.push(('*', client_cert_error(crt, key, &e))),
        }
    }
    builder
        .timeout(Duration::from_secs(settings.timeout_secs.max(1)))
        .danger_accept_invalid_certs(!settings.validate_ssl || tls.skip_verify)
        .redirect(if follow && settings.follow_redirects {
            reqwest::redirect::Policy::limited(settings.max_redirects)
        } else {
            reqwest::redirect::Policy::none()
        })
        .user_agent(settings.user_agent.clone())
        .build()
        .map_err(|e| format!("{e}"))
}

/// Gets an OAuth 2 access token. `o` is the token URL, client id and secret, scope, grant type and the two
/// grant-specific fields (user name and password, or authorization URL and redirect URI).
fn fetch_oauth_token(
    client: &reqwest::blocking::Client,
    o: &[String; 7],
    tl: &mut Timeline,
    host: &dyn crate::platform::Host,
) -> Result<String, String> {
    let mut form: Vec<(&str, String)> = vec![("grant_type", o[4].clone())];
    if o[4] == "password" {
        form.push(("username", o[5].clone()));
        form.push(("password", o[6].clone()));
    }
    if o[4] == "authorization_code" {
        let code = authorize_in_browser(o, &mut tl.clone(), host)?;
        tl.push(('*', "Received authorization code".into()));
        form.push(("code", code));
        form.push(("redirect_uri", o[6].clone()));
        form.push(("client_id", o[1].clone()));
    }
    if !o[3].is_empty() && o[4] != "authorization_code" {
        form.push(("scope", o[3].clone()));
    }
    tl.push(('*', format!("Requesting OAuth 2 token from {}", o[0])));
    client
        .post(&o[0])
        .basic_auth(&o[1], Some(&o[2]))
        .form(&form)
        .send()
        .map_err(|e| e.to_string())
        .and_then(|r| {
            let st = r.status();
            let t = r.text().map_err(|e| e.to_string())?;
            if !st.is_success() {
                return Err(format!("token endpoint returned {st}: {t}"));
            }
            serde_json::from_str::<serde_json::Value>(&t)
                .ok()
                .and_then(|v| v["access_token"].as_str().map(String::from))
                .ok_or_else(|| "token response has no access_token".to_string())
        })
}

/// Sends a probe and, when the server asks for Digest authentication, adds the answering Authorization header.
fn answer_digest(client: &reqwest::blocking::Client, p: &mut Prepared, user: &str, pass: &str, tl: &mut Timeline) {
    let mut probe = client.request(
        reqwest::Method::from_bytes(p.method.as_bytes()).unwrap_or(reqwest::Method::GET),
        &p.url,
    );
    for (k, v) in &p.headers {
        probe = probe.header(k.as_str(), v.as_str());
    }
    match probe.send() {
        Ok(r) if r.status().as_u16() == 401 => {
            let ch = r
                .headers()
                .get_all("www-authenticate")
                .iter()
                .filter_map(|h| h.to_str().ok())
                .find(|h| h.trim_start().to_lowercase().starts_with("digest"))
                .map(String::from);
            let answer = match ch {
                Some(c) => digest_header(&c, user, pass, &p.method, &p.url),
                None => Err("Server sent no usable Digest challenge".into()),
            };
            match answer {
                Ok(h) => {
                    tl.push(('*', "Answering Digest authentication challenge".into()));
                    p.headers.push(("Authorization".into(), h));
                }
                Err(reason) => tl.push(('*', reason)),
            }
        }
        Ok(_) => tl.push(('*', "Server did not ask for Digest authentication".into())),
        Err(e) => tl.push(('*', format!("Digest probe failed: {e}"))),
    }
}

/// Adds the jar's cookies for the request's domain, unless the request sets its own Cookie header.
fn attach_cookies(
    mut rb: reqwest::blocking::RequestBuilder,
    p: &Prepared,
    jar: &[Cookie],
    tl: &mut Timeline,
) -> reqwest::blocking::RequestBuilder {
    let domain = cookie_domain(&p.url);
    let header: Vec<String> = jar
        .iter()
        .filter(|c| domain == c.domain || domain.ends_with(&format!(".{}", c.domain.trim_start_matches('.'))))
        .map(|c| format!("{}={}", c.name, c.value))
        .collect();
    if !header.is_empty() && !p.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("cookie")) {
        let v = header.join("; ");
        tl.push(('>', format!("Cookie: {v}")));
        rb = rb.header("Cookie", v);
    }
    rb
}

/// Adds the body. A file that cannot be opened is an error, reported before anything is sent.
fn attach_body(
    rb: reqwest::blocking::RequestBuilder,
    body: PreparedBody,
    tl: &mut Timeline,
) -> Result<reqwest::blocking::RequestBuilder, String> {
    Ok(match body {
        PreparedBody::None => rb,
        PreparedBody::Raw(s) => {
            tl.push(('|', s.clone()));
            rb.body(s)
        }
        PreparedBody::Form(f) => {
            let s = f
                .iter()
                .map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v)))
                .collect::<Vec<_>>()
                .join("&");
            tl.push(('|', s.clone()));
            rb.body(s)
        }
        PreparedBody::File(path) => {
            let file = std::fs::File::open(&path).map_err(|e| format!("Could not read file {path}: {e}"))?;
            tl.push(('|', format!("<file {path}>")));
            rb.body(file)
        }
        PreparedBody::Multipart(f) => {
            let mut form = reqwest::blocking::multipart::Form::new();
            for (k, v) in f {
                if let Some(path) = v.strip_prefix('@') {
                    form = form
                        .file(k.clone(), path)
                        .map_err(|e| format!("Could not read file {path}: {e}"))?;
                } else {
                    form = form.text(k, v);
                }
            }
            rb.multipart(form)
        }
    })
}

/// Records the status, headers, cookies and body of a response that arrived.
fn record_response(res: &mut Response, mut r: reqwest::blocking::Response, start: Instant) {
    res.elapsed_ms = start.elapsed().as_millis();
    res.status = r.status().as_u16();
    res.status_text = r
        .status()
        .canonical_reason()
        .map(|s| s.to_string())
        .unwrap_or_else(|| status_text(res.status).to_string());
    res.url = r.url().to_string();
    res.timeline
        .push(('<', format!("HTTP/1.1 {} {}", res.status, res.status_text)));
    for (k, v) in r.headers() {
        let v = v.to_str().unwrap_or("<binary>").to_string();
        res.timeline.push(('<', format!("{k}: {v}")));
        if k.as_str().eq_ignore_ascii_case("set-cookie")
            && let Some(cookie) = parse_set_cookie(&v, &res.url)
        {
            res.cookies.push(cookie);
        }
        res.headers.push((k.to_string(), v));
    }
    match read_body(&mut r) {
        Ok((size, body, file)) => {
            res.size = size;
            res.body = body;
            res.body_file = file;
        }
        Err(e) => res.error = Some(format!("Error reading body: {e}")),
    }
    res.elapsed_ms = start.elapsed().as_millis();
    res.timeline
        .push(('*', format!("Received {} bytes in {} ms", res.size, res.elapsed_ms)));
}

/// One Set-Cookie header as a jar cookie, with its Path and Domain attributes. The domain defaults to the
/// response URL's host.
fn parse_set_cookie(v: &str, url: &str) -> Option<Cookie> {
    let (nv, _) = v.split_once(';').unwrap_or((v, ""));
    let (n, val) = nv.split_once('=')?;
    let mut path = "/".to_string();
    let mut domain = cookie_domain(url);
    for attr in v.split(';').skip(1) {
        let attr = attr.trim();
        if let Some(pth) = attr.strip_prefix("Path=").or_else(|| attr.strip_prefix("path=")) {
            path = pth.to_string();
        }
        if let Some(d) = attr.strip_prefix("Domain=").or_else(|| attr.strip_prefix("domain=")) {
            domain = d.trim_start_matches('.').to_string();
        }
    }
    Some(Cookie {
        domain,
        path,
        name: n.trim().into(),
        value: val.trim().into(),
    })
}

// ---------------------------------------------------------------------------
// Digest authentication (RFC 7616 / 2617)
// ---------------------------------------------------------------------------

/// Explains why a client certificate did not load. PKCS#12 bundles and
/// passphrase-protected keys are not supported yet, so those get a hint on
/// how to convert them to an unencrypted PEM pair.
fn client_cert_error(crt: &str, key: &str, err: &str) -> String {
    let pkcs12 = [crt, key].iter().any(|f| f.ends_with(".p12") || f.ends_with(".pfx"));
    let encrypted = std::fs::read_to_string(key)
        .map(|k| k.contains("ENCRYPTED PRIVATE KEY"))
        .unwrap_or(false);
    if pkcs12 {
        "Could not load client certificate: PKCS#12 (.p12/.pfx) bundles are not supported yet. \
         Convert with: openssl pkcs12 -in bundle.p12 -out client.pem -nodes, then use client.pem \
         as both the certificate and the key."
            .to_string()
    } else if encrypted {
        "Could not load client certificate: the private key is passphrase-protected, which is not \
         supported yet. Remove the passphrase with: openssl rsa -in key.pem -out key-plain.pem"
            .to_string()
    } else {
        format!("Could not load client certificate: {err}")
    }
}

/// A body larger than this is written to a file in the app's `responses` folder instead of kept in memory.
pub const SPILL_BYTES: usize = 8 * 1024 * 1024;

static SPILL_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Read a response body in chunks. The first [`SPILL_BYTES`] stay in memory; once a body goes past that, the
/// whole body is written to a file and the rest is appended to it. Returns the size, the in-memory bytes and
/// the file when there is one.
pub(crate) fn read_body(r: &mut impl std::io::Read) -> Result<(usize, Vec<u8>, Option<std::path::PathBuf>), String> {
    use std::io::Write;
    let mut mem = Vec::new();
    let mut spill: Option<(std::path::PathBuf, std::fs::File)> = None;
    let mut total = 0usize;
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let n = r.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        total += n;
        if spill.is_none() && mem.len() + n > SPILL_BYTES {
            let dir = app_dir().join("responses");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let seq = SPILL_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = dir.join(format!("body-{}-{seq}.bin", std::process::id()));
            let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
            f.write_all(&mem).map_err(|e| e.to_string())?;
            drop(std::mem::take(&mut mem));
            spill = Some((path, f));
        }
        match spill.as_mut() {
            Some((_, f)) => f.write_all(&chunk[..n]).map_err(|e| e.to_string())?,
            None => mem.extend_from_slice(&chunk[..n]),
        }
    }
    Ok((total, mem, spill.map(|(path, _)| path)))
}

/// Remove the spilled response bodies left by an earlier run. Responses are not saved, so nothing refers to
/// these files once the app has started; errors are ignored because a missing folder is the normal case.
#[allow(
    clippy::disallowed_methods,
    reason = "the responses folder inside the app's data directory belongs to this module"
)]
pub fn clear_spilled_bodies() {
    let _ = std::fs::remove_dir_all(app_dir().join("responses"));
}

#[cfg(test)]
mod spill_cleanup_tests {
    use super::*;

    #[test]
    fn clearing_removes_spilled_bodies_from_an_earlier_run() {
        let dir = app_dir().join("responses");
        std::fs::create_dir_all(&dir).expect("folder");
        let file = dir.join("body-old-test.bin");
        std::fs::write(&file, b"old body").expect("write");
        clear_spilled_bodies();
        assert!(!file.exists());
        clear_spilled_bodies();
    }
}
