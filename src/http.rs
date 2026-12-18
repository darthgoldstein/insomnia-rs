//! HTTP engine: builds a request from the model, sends it on a worker thread
//! and returns a `Response` with timing, headers, cookies and a timeline.

use crate::model::*;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct Response {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub elapsed_ms: u128,
    pub size: usize,
    pub timeline: Vec<(char, String)>,
    pub cookies: Vec<Cookie>,
    pub url: String,
    pub error: Option<String>,
    pub at: u64,
}

impl Response {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    pub fn content_type(&self) -> String {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.to_lowercase())
            .unwrap_or_default()
    }
    pub fn image_format(&self) -> Option<gpui::ImageFormat> {
        let ct = self.content_type();
        Some(if ct.contains("image/png") {
            gpui::ImageFormat::Png
        } else if ct.contains("image/jpeg") || ct.contains("image/jpg") {
            gpui::ImageFormat::Jpeg
        } else if ct.contains("image/gif") {
            gpui::ImageFormat::Gif
        } else if ct.contains("image/webp") {
            gpui::ImageFormat::Webp
        } else if ct.contains("image/svg") {
            gpui::ImageFormat::Svg
        } else if ct.contains("image/bmp") {
            gpui::ImageFormat::Bmp
        } else {
            return None;
        })
    }
    pub fn is_json(&self) -> bool {
        self.content_type().contains("json")
    }
    pub fn language(&self) -> &'static str {
        let ct = self.content_type();
        if ct.contains("json") {
            "json"
        } else if ct.contains("html") || ct.contains("xml") {
            "html"
        } else if ct.contains("yaml") {
            "yaml"
        } else {
            "plaintext"
        }
    }
    /// Pretty-printed body for the preview tab.
    pub fn pretty(&self) -> String {
        let t = self.text();
        if (self.is_json() || t.trim_start().starts_with('{') || t.trim_start().starts_with('['))
            && let Ok(v) = serde_json::from_str::<serde_json::Value>(&t)
            && let Ok(p) = serde_json::to_string_pretty(&v)
        {
            return p;
        }
        t
    }
}

pub fn status_text(code: u16) -> &'static str {
    match code {
        100 => "Continue",
        101 => "Switching Protocols",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        410 => "Gone",
        415 => "Unsupported Media Type",
        418 => "I'm a teapot",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "",
    }
}

pub fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn base64(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// A fully-resolved request, after variable interpolation.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: PreparedBody,
    /// (username, password) when Digest auth is selected; resolved against the server challenge at send time.
    pub digest: Option<(String, String)>,
    /// OAuth 2 token request: (token_url, client_id, client_secret, scope, grant, username, password)
    pub oauth: Option<[String; 7]>,
}

#[derive(Clone, Debug)]
pub enum PreparedBody {
    None,
    Raw(String),
    Form(Vec<(String, String)>),
    Multipart(Vec<(String, String)>),
}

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

fn cookie_domain(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_string()
}

/// TLS material for one request: optional extra CA bundle and a matching client certificate (cert PEM path, key PEM path).
#[derive(Clone, Debug, Default)]
pub struct Tls {
    pub ca: String,
    pub client: Option<(String, String)>,
}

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
        at: crate::model::now_secs(),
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
            Err(e) => tl.push(('*', format!("Could not load client certificate: {e}"))),
        }
    }
    let client = builder
        .timeout(Duration::from_secs(settings.timeout_secs.max(1)))
        .danger_accept_invalid_certs(!settings.validate_ssl)
        .redirect(if follow && settings.follow_redirects {
            reqwest::redirect::Policy::limited(settings.max_redirects)
        } else {
            reqwest::redirect::Policy::none()
        })
        .user_agent(settings.user_agent.clone())
        .build();
    let client = match client {
        Ok(c) => c,
        Err(e) => {
            res.error = Some(format!("{e}"));
            return res;
        }
    };

    if let Some(o) = p.oauth.clone() {
        let mut form: Vec<(&str, String)> = vec![("grant_type", o[4].clone())];
        if o[4] == "password" {
            form.push(("username", o[5].clone()));
            form.push(("password", o[6].clone()));
        }
        if o[4] == "authorization_code" {
            match authorize_in_browser(&o, &mut tl.clone(), host) {
                Ok(code) => {
                    tl.push(('*', "Received authorization code".into()));
                    form.push(("code", code));
                    form.push(("redirect_uri", o[6].clone()));
                    form.push(("client_id", o[1].clone()));
                }
                Err(e) => {
                    res.error = Some(format!("OAuth 2: {e}"));
                    return res;
                }
            }
        }
        if !o[3].is_empty() && o[4] != "authorization_code" {
            form.push(("scope", o[3].clone()));
        }
        tl.push(('*', format!("Requesting OAuth 2 token from {}", o[0])));
        let tok = client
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
            });
        match tok {
            Ok(t) => p.headers.push(("Authorization".into(), format!("Bearer {t}"))),
            Err(e) => {
                res.error = Some(format!("OAuth 2: {e}"));
                return res;
            }
        }
    }

    if let Some((u, pw)) = p.digest.clone() {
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
                match ch.and_then(|c| digest_header(&c, &u, &pw, &p.method, &p.url)) {
                    Some(h) => {
                        tl.push(('*', "Answering Digest authentication challenge".into()));
                        p.headers.push(("Authorization".into(), h));
                    }
                    None => tl.push(('*', "Server sent no usable Digest challenge".into())),
                }
            }
            Ok(_) => tl.push(('*', "Server did not ask for Digest authentication".into())),
            Err(e) => tl.push(('*', format!("Digest probe failed: {e}"))),
        }
    }

    let method = reqwest::Method::from_bytes(p.method.as_bytes()).unwrap_or(reqwest::Method::GET);
    let mut rb = client.request(method, &p.url);
    tl.push(('>', format!("{} {}", p.method, p.url)));
    for (k, v) in &p.headers {
        rb = rb.header(k.as_str(), v.as_str());
        tl.push(('>', format!("{k}: {v}")));
    }
    if settings.send_cookies {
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
    }
    match p.body {
        PreparedBody::None => {}
        PreparedBody::Raw(s) => {
            tl.push(('|', s.clone()));
            rb = rb.body(s);
        }
        PreparedBody::Form(f) => {
            let s = f
                .iter()
                .map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v)))
                .collect::<Vec<_>>()
                .join("&");
            tl.push(('|', s.clone()));
            rb = rb.body(s);
        }
        PreparedBody::Multipart(f) => {
            let mut form = reqwest::blocking::multipart::Form::new();
            for (k, v) in f {
                if let Some(path) = v.strip_prefix('@') {
                    match form.file(k.clone(), path) {
                        Ok(f2) => form = f2,
                        Err(e) => {
                            res.error = Some(format!("Could not read file {path}: {e}"));
                            return res;
                        }
                    }
                } else {
                    form = form.text(k, v);
                }
            }
            rb = rb.multipart(form);
        }
    }

    let start = Instant::now();
    let resp = rb.send();
    match resp {
        Ok(r) => {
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
                    && let Some((nv, _)) = v.split_once(';').or(Some((v.as_str(), "")))
                    && let Some((n, val)) = nv.split_once('=')
                {
                    let mut path = "/".to_string();
                    let mut domain = cookie_domain(&res.url);
                    for attr in v.split(';').skip(1) {
                        let attr = attr.trim();
                        if let Some(pth) = attr.strip_prefix("Path=").or_else(|| attr.strip_prefix("path=")) {
                            path = pth.to_string();
                        }
                        if let Some(d) = attr.strip_prefix("Domain=").or_else(|| attr.strip_prefix("domain=")) {
                            domain = d.trim_start_matches('.').to_string();
                        }
                    }
                    res.cookies.push(Cookie {
                        domain,
                        path,
                        name: n.trim().into(),
                        value: val.trim().into(),
                    });
                }
                res.headers.push((k.to_string(), v));
            }
            match r.bytes() {
                Ok(b) => {
                    res.size = b.len();
                    res.body = b.to_vec();
                }
                Err(e) => res.error = Some(format!("Error reading body: {e}")),
            }
            res.elapsed_ms = start.elapsed().as_millis();
            res.timeline
                .push(('*', format!("Received {} bytes in {} ms", res.size, res.elapsed_ms)));
        }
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

// ---------------------------------------------------------------------------
// Digest authentication (RFC 7616 / 2617)
// ---------------------------------------------------------------------------

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash(alg: &str, s: &str) -> String {
    use md5::Digest as _;
    if alg.to_uppercase().starts_with("SHA-256") {
        hex(&sha2::Sha256::digest(s.as_bytes()))
    } else {
        hex(&md5::Md5::digest(s.as_bytes()))
    }
}

fn parse_challenge(h: &str) -> std::collections::HashMap<String, String> {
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
mod digest_tests {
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

fn shell_quote(s: &str) -> String {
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

fn shell_split(s: &str) -> Vec<String> {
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
mod tests {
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
mod e2e {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn sends_real_request() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let body = r#"{"ok":true}"#;
            write!(s, "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nSet-Cookie: sid=abc; Path=/\r\nContent-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
            req
        });
        let mut r = RequestData::default();
        r.method = "POST".into();
        r.url = format!("127.0.0.1:{port}/x");
        r.params.push(Pair::new("a", "b c"));
        r.body_kind = BodyKind::Json;
        r.body_text = "{\"n\":{{ _.n }}}".into();
        r.auth = Auth {
            kind: AuthKind::Bearer,
            b: "tok".into(),
            c: "Bearer".into(),
            ..Default::default()
        };
        let p = prepare(&r, &serde_json::json!({"n": 5}));
        let res = send(
            p,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let req = h.join().unwrap();
        assert!(req.starts_with("POST /x?a=b%20c HTTP/1.1"), "{req}");
        assert!(req.to_lowercase().contains("authorization: bearer tok"));
        assert!(req.contains("{\"n\":5}"));
        assert_eq!(res.status, 201, "{:?}", res.error);
        assert!(res.is_json());
        assert_eq!(res.cookies[0].name, "sid");
        assert!(res.pretty().contains("\"ok\": true"));
    }

    #[test]
    fn oauth2_client_credentials_and_digest() {
        // server handles 3 connections: token request, digest probe (401), then the real request
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let mut seen = vec![];
            for i in 0..2 {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                if i == 0 {
                    let body = r#"{"access_token":"T0K","token_type":"bearer"}"#;
                    write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
                } else {
                    write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
                }
                seen.push(req);
            }
            seen
        });
        let mut r = RequestData::default();
        r.url = format!("127.0.0.1:{port}/api");
        r.auth = Auth {
            kind: AuthKind::OAuth2,
            a: format!("http://127.0.0.1:{port}/token"),
            b: "cid".into(),
            c: "sec".into(),
            d: "read".into(),
            g: "client_credentials".into(),
            ..Default::default()
        };
        let res = send(
            prepare(&r, &serde_json::json!({})),
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let seen = h.join().unwrap();
        assert_eq!(res.status, 200, "{:?}", res.error);
        assert!(seen[0].starts_with("POST /token"));
        assert!(seen[0].contains("grant_type=client_credentials") && seen[0].contains("scope=read"));
        assert!(
            seen[1].to_lowercase().contains("authorization: bearer t0k") || seen[1].contains("Bearer T0K"),
            "{}",
            seen[1]
        );
    }
}

pub fn json_filter(text: &str, path: &str) -> Result<String, String> {
    use serde_json::Value;
    let root: Value = serde_json::from_str(text).map_err(|e| format!("Response is not JSON: {e}"))?;
    let path = path.trim();
    if path.is_empty() {
        return Ok(serde_json::to_string_pretty(&root).unwrap_or_default());
    }
    let chars: Vec<char> = path.chars().collect();
    let mut i = 0;
    if chars.first() == Some(&'$') {
        i = 1;
    }
    let mut cur: Vec<Value> = vec![root];
    fn descend(v: &Value, out: &mut Vec<Value>) {
        out.push(v.clone());
        match v {
            Value::Object(m) => m.values().for_each(|c| descend(c, out)),
            Value::Array(a) => a.iter().for_each(|c| descend(c, out)),
            _ => {}
        }
    }
    while i < chars.len() {
        match chars[i] {
            '.' => {
                let recursive = chars.get(i + 1) == Some(&'.');
                i += if recursive { 2 } else { 1 };
                let start = i;
                while i < chars.len() && chars[i] != '.' && chars[i] != '[' {
                    i += 1;
                }
                let key: String = chars[start..i].iter().collect();
                let mut next = vec![];
                for v in &cur {
                    let pool: Vec<Value> = if recursive {
                        let mut o = vec![];
                        descend(v, &mut o);
                        o
                    } else {
                        vec![v.clone()]
                    };
                    for p in pool {
                        match (&p, key.as_str()) {
                            (Value::Object(m), "*") => next.extend(m.values().cloned()),
                            (Value::Array(a), "*") => next.extend(a.iter().cloned()),
                            (Value::Object(m), k) => {
                                if let Some(x) = m.get(k) {
                                    next.push(x.clone())
                                }
                            }
                            _ => {}
                        }
                    }
                }
                cur = next;
            }
            '[' => {
                let end = chars[i..]
                    .iter()
                    .position(|c| *c == ']')
                    .map(|p| p + i)
                    .ok_or("Unclosed [")?;
                let inner: String = chars[i + 1..end].iter().collect();
                let inner = inner.trim().to_string();
                i = end + 1;
                let mut next = vec![];
                for v in &cur {
                    if inner == "*" {
                        match v {
                            Value::Array(a) => next.extend(a.iter().cloned()),
                            Value::Object(m) => next.extend(m.values().cloned()),
                            _ => {}
                        }
                    } else if let Ok(n) = inner.parse::<i64>() {
                        if let Value::Array(a) = v {
                            let idx = if n < 0 { a.len() as i64 + n } else { n };
                            if idx >= 0
                                && let Some(x) = a.get(idx as usize)
                            {
                                next.push(x.clone());
                            }
                        }
                    } else {
                        let k = inner.trim_matches(|c| c == '\'' || c == '"');
                        if let Value::Object(m) = v
                            && let Some(x) = m.get(k)
                        {
                            next.push(x.clone());
                        }
                    }
                }
                cur = next;
            }
            c => return Err(format!("Unexpected '{c}' in path")),
        }
    }
    let out = Value::Array(cur);
    serde_json::to_string_pretty(&out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod jp {
    use super::*;
    #[test]
    fn filters() {
        let t = r#"{"a":{"b":[{"c":1},{"c":2}]}}"#;
        assert_eq!(json_filter(t, "$.a.b[*].c").unwrap().replace(['\n', ' '], ""), "[1,2]");
        assert_eq!(json_filter(t, "$..c").unwrap().replace(['\n', ' '], ""), "[1,2]");
        assert_eq!(json_filter(t, "$.a.b[1].c").unwrap().replace(['\n', ' '], ""), "[2]");
    }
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
mod tls_tests {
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

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    let (mut buf, mut bits) = (0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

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

/// Replace `{% response 'body', 'req_id', 'filter' %}` tags using `lookup(request_id)`.
pub fn resolve_response_tags(s: &str, lookup: &dyn Fn(&str) -> Option<Response>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{%") {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find("%}") else { break };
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
                        Ok(v) => match serde_json::from_str::<serde_json::Value>(&v) {
                            Ok(serde_json::Value::String(s)) => s,
                            Ok(serde_json::Value::Array(a)) if a.len() == 1 => match &a[0] {
                                serde_json::Value::String(s) => s.clone(),
                                o => o.to_string(),
                            },
                            Ok(o) => o.to_string(),
                            Err(_) => v,
                        },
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
mod chain_tests {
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

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() && i + 2 <= (b.len() - 1) => {
                if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Authorization-code flow: open the system browser, wait for the redirect on the loopback port, return the code.
/// `o`: [token_url, client_id, client_secret, scope, grant, authorize_url, redirect_url]
fn authorize_in_browser(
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
mod authcode_tests {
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

#[cfg(test)]
mod helper_edge_tests {
    use super::{base64, base64_decode, host_matches, host_of, json_filter, pct_encode, status_text, tag_args};

    #[test]
    fn base64_round_trips_all_padding_lengths() {
        for input in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
            let enc = base64(input);
            assert_eq!(base64_decode(&enc).as_deref(), Some(input), "input {input:?}");
        }
        assert_eq!(base64("foobar".as_bytes()), "Zm9vYmFy");
        assert_eq!(base64_decode("!!!"), None);
    }

    #[test]
    fn pct_encode_keeps_unreserved_and_encodes_the_rest() {
        assert_eq!(pct_encode("abc-_.~XYZ019"), "abc-_.~XYZ019");
        assert_eq!(pct_encode("a b/é"), "a%20b%2F%C3%A9");
    }

    #[test]
    fn status_text_covers_known_and_unknown_codes() {
        assert_eq!(status_text(200), "OK");
        assert_eq!(status_text(404), "Not Found");
        assert_eq!(status_text(999), "");
    }

    #[test]
    fn host_helpers_handle_ports_and_wildcards() {
        // host_of keeps the port; host_matches accepts an optional port in the pattern.
        assert_eq!(host_of("https://api.example.com:8443/x?y=1"), "api.example.com:8443");
        assert!(host_matches("*.example.com", "api.example.com"));
        assert!(host_matches("example.com", "example.com"));
        assert!(!host_matches("*.example.com", "evil.com"));
    }

    #[test]
    fn json_filter_reports_bad_paths_and_bad_json() {
        assert!(json_filter("{\"a\":1}", "$.a").is_ok());
        assert!(json_filter("{\"a\":1}", "a").is_err(), "paths must start with $ or .");
        assert!(json_filter("not json", "a").is_err());
        assert!(json_filter("{\"a\":1}", "[[[").is_err());
    }

    #[test]
    fn tag_args_splits_quoted_and_bare_arguments() {
        assert_eq!(tag_args("'a,b' c,d"), vec!["a,b c".to_string(), "d".to_string()]);
        // Empty input yields one empty argument; callers check for empty args before calling this.
        assert_eq!(tag_args(""), vec![String::new()]);
    }
}

#[cfg(test)]
mod send_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// One-shot loopback HTTP server: answers each canned response in order, closing every connection, and
    /// returns the raw requests it saw.
    fn serve(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for reply in responses {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    let n = stream.read(&mut chunk).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..end]).to_lowercase();
                        let len = head
                            .lines()
                            .find_map(|l| {
                                l.strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if buf.len() >= end + 4 + len {
                            break;
                        }
                    }
                }
                seen.push(String::from_utf8_lossy(&buf).to_string());
                let _ = stream.write_all(reply.as_bytes());
                let _ = stream.flush();
            }
            seen
        });
        (format!("http://{addr}"), handle)
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn prepared(url: String) -> Prepared {
        Prepared {
            method: "GET".into(),
            url,
            headers: vec![],
            body: PreparedBody::None,
            digest: None,
            oauth: None,
        }
    }

    fn timeline_has(res: &Response, needle: &str) -> bool {
        res.timeline.iter().any(|(_, t)| t.contains(needle))
    }

    #[test]
    fn get_collects_status_headers_body_cookies_and_timeline() {
        let (base, server) = serve(vec![
            "HTTP/1.1 200 OK\r\nSet-Cookie: sid=abc; Path=/x; Domain=.127.0.0.1\r\nX-A: b\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi".into(),
        ]);
        let res = send(
            prepared(format!("{base}/hello")),
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let seen = server.join().expect("server");
        assert_eq!(res.error, None);
        assert_eq!(res.status, 200);
        assert_eq!(res.status_text, "OK");
        assert_eq!(res.body, b"hi");
        assert_eq!(res.size, 2);
        assert!(res.headers.iter().any(|(k, v)| k == "x-a" && v == "b"));
        let c = &res.cookies[0];
        assert_eq!(
            (c.name.as_str(), c.value.as_str(), c.path.as_str()),
            ("sid", "abc", "/x")
        );
        assert!(timeline_has(&res, "HTTP/1.1 200 OK"));
        assert!(timeline_has(&res, "Received 2 bytes"));
        assert!(seen[0].starts_with("GET /hello"));
    }

    #[test]
    fn stored_cookies_are_sent_and_an_explicit_cookie_header_wins() {
        let jar = vec![Cookie {
            domain: "127.0.0.1".into(),
            path: "/".into(),
            name: "a".into(),
            value: "1".into(),
        }];
        let (base, server) = serve(vec![ok(""), ok("")]);
        let _ = send(
            prepared(format!("{base}/")),
            &Settings::default(),
            jar.clone(),
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let mut own = prepared(format!("{base}/"));
        own.headers.push(("Cookie".into(), "mine=1".into()));
        let _ = send(
            own,
            &Settings::default(),
            jar,
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let seen = server.join().expect("server");
        assert!(seen[0].to_lowercase().contains("cookie: a=1"), "{}", seen[0]);
        assert!(!seen[1].to_lowercase().contains("a=1"));
    }

    #[test]
    fn cookies_are_not_sent_when_disabled() {
        let jar = vec![Cookie {
            domain: "127.0.0.1".into(),
            path: "/".into(),
            name: "a".into(),
            value: "1".into(),
        }];
        let (base, server) = serve(vec![ok("")]);
        let settings = Settings {
            send_cookies: false,
            ..Settings::default()
        };
        let _ = send(
            prepared(format!("{base}/")),
            &settings,
            jar,
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let seen = server.join().expect("server");
        assert!(!seen[0].to_lowercase().contains("cookie:"));
    }

    #[test]
    fn request_bodies_are_sent_in_each_form() {
        let dir = std::env::temp_dir().join(format!("insomnia-rs-send-{}", new_id("t")));
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("upload.txt");
        std::fs::write(&file, "FILECONTENT").expect("write");

        // Four requests reach the server: the unreadable-file case fails before sending anything.
        let (base, server) = serve(vec![ok(""), ok(""), ok(""), ok("")]);
        let mut raw = prepared(format!("{base}/raw"));
        raw.method = "POST".into();
        raw.body = PreparedBody::Raw("payload".into());
        let _ = send(
            raw,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );

        let mut form = prepared(format!("{base}/form"));
        form.method = "POST".into();
        form.body = PreparedBody::Form(vec![("a b".into(), "c&d".into())]);
        let _ = send(
            form,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );

        let mut multi = prepared(format!("{base}/multi"));
        multi.method = "POST".into();
        multi.body = PreparedBody::Multipart(vec![
            ("title".into(), "hello".into()),
            ("file".into(), format!("@{}", file.display())),
        ]);
        let _ = send(
            multi,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );

        let mut missing = prepared(format!("{base}/missing"));
        missing.method = "POST".into();
        missing.body = PreparedBody::Multipart(vec![("file".into(), "@/no/such/file".into())]);
        let res = send(
            missing,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        assert!(res.error.unwrap_or_default().contains("Could not read file"));

        let mut bad_method = prepared(format!("{base}/odd"));
        bad_method.method = "BAD METHOD".into();
        let _ = send(
            bad_method,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );

        let seen = server.join().expect("server");
        assert!(seen[0].contains("payload"));
        assert!(
            seen[1].contains("a+b=c%26d") || seen[1].contains("a%20b=c%26d"),
            "{}",
            seen[1]
        );
        assert!(seen[2].contains("FILECONTENT") && seen[2].contains("hello"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn redirects_are_followed_only_when_asked() {
        let (base, server) = serve(vec![
            "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            ok("done"),
        ]);
        let res = send(
            prepared(format!("{base}/start")),
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert_eq!(res.status, 200);
        assert!(res.url.ends_with("/final"));

        let (base, server) = serve(vec![
            "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        ]);
        let res = send(
            prepared(format!("{base}/start")),
            &Settings::default(),
            vec![],
            false,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert_eq!(res.status, 302);
    }

    #[test]
    fn connection_failures_are_reported_in_the_timeline() {
        let res = send(
            prepared("http://127.0.0.1:1/".into()),
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        assert!(res.error.is_some());
        assert!(timeline_has(&res, "Error:"));
    }

    #[test]
    fn proxy_settings_are_applied_or_reported() {
        let mut settings = Settings {
            proxy: "http://127.0.0.1:9".into(),
            no_proxy: "127.0.0.1".into(),
            ..Settings::default()
        };
        let (base, server) = serve(vec![ok("")]);
        let res = send(
            prepared(format!("{base}/")),
            &settings,
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert!(timeline_has(&res, "Using proxy http://127.0.0.1:9"));

        settings.proxy = "::not a proxy::".into();
        settings.no_proxy = String::new();
        let res = send(
            prepared("http://127.0.0.1:1/".into()),
            &settings,
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        assert!(timeline_has(&res, "Ignoring invalid proxy"));
    }

    #[test]
    fn missing_certificates_are_reported_not_fatal() {
        let tls = Tls {
            ca: "/no/such/ca.pem".into(),
            client: Some(("/no/such/cert.pem".into(), "/no/such/key.pem".into())),
        };
        let res = send(
            prepared("http://127.0.0.1:1/".into()),
            &Settings::default(),
            vec![],
            true,
            tls,
            &crate::platform::testing::Recorder::default(),
        );
        assert!(timeline_has(&res, "Could not load CA certificate"));
        assert!(timeline_has(&res, "Could not load client certificate"));
    }

    #[test]
    fn digest_challenge_is_answered_once() {
        let (base, server) = serve(vec![
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"r\", nonce=\"n\", qop=\"auth\", algorithm=MD5\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            ok("secret"),
        ]);
        let mut p = prepared(format!("{base}/d"));
        p.digest = Some(("user".into(), "pw".into()));
        let res = send(
            p,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let seen = server.join().expect("server");
        assert_eq!(res.status, 200);
        assert!(timeline_has(&res, "Answering Digest"));
        assert!(seen[1].to_lowercase().contains("authorization: digest"));
    }

    #[test]
    fn digest_without_a_usable_challenge_is_reported() {
        let (base, server) = serve(vec![
            "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"r\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
            ok(""),
        ]);
        let mut p = prepared(format!("{base}/d"));
        p.digest = Some(("user".into(), "pw".into()));
        let res = send(
            p,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert!(timeline_has(&res, "no usable Digest challenge"));
    }

    #[test]
    fn digest_is_skipped_when_the_server_does_not_ask() {
        let (base, server) = serve(vec![ok(""), ok("")]);
        let mut p = prepared(format!("{base}/d"));
        p.digest = Some(("user".into(), "pw".into()));
        let res = send(
            p,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert!(timeline_has(&res, "did not ask for Digest"));
    }

    #[test]
    fn oauth_password_grant_adds_a_bearer_token() {
        let token = "{\"access_token\":\"tok123\"}";
        let (base, server) = serve(vec![ok(token), ok("api")]);
        let mut p = prepared(format!("{base}/api"));
        p.oauth = Some([
            format!("{base}/token"),
            "cid".into(),
            "csec".into(),
            "read".into(),
            "password".into(),
            "user".into(),
            "pw".into(),
        ]);
        let res = send(
            p,
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let seen = server.join().expect("server");
        assert_eq!(res.error, None);
        assert!(seen[0].contains("grant_type=password"));
        assert!(
            seen[1].to_lowercase().contains("authorization: bearer tok123"),
            "{}",
            seen[1]
        );
    }

    #[test]
    fn oauth_failures_are_reported() {
        let oauth = |base: &str| {
            let mut p = prepared(format!("{base}/api"));
            p.oauth = Some([
                format!("{base}/token"),
                "cid".into(),
                "csec".into(),
                String::new(),
                "client_credentials".into(),
                String::new(),
                String::new(),
            ]);
            p
        };
        let (base, server) = serve(vec![
            "HTTP/1.1 400 Bad Request\r\nContent-Length: 3\r\nConnection: close\r\n\r\nnop".into(),
        ]);
        let res = send(
            oauth(&base),
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert!(res.error.unwrap_or_default().contains("token endpoint returned 400"));

        let (base, server) = serve(vec![ok("{\"other\":1}")]);
        let res = send(
            oauth(&base),
            &Settings::default(),
            vec![],
            true,
            Tls::default(),
            &crate::platform::testing::Recorder::default(),
        );
        let _ = server.join();
        assert!(res.error.unwrap_or_default().contains("no access_token"));
    }
}

#[cfg(test)]
mod response_tests {
    use super::*;

    fn resp(ct: &str, body: &[u8]) -> Response {
        Response {
            headers: vec![("Content-Type".into(), ct.into())],
            body: body.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn every_listed_status_has_a_reason_and_unknown_codes_fall_back() {
        for code in [
            100, 101, 200, 201, 202, 204, 206, 301, 302, 303, 304, 307, 308, 400, 401, 403, 404, 405, 408, 409, 410,
            415, 418, 422, 429, 500, 501, 502, 503, 504,
        ] {
            assert_ne!(status_text(code), "", "code {code}");
        }
        assert_eq!(status_text(200), "OK");
        assert_eq!(status_text(799), "");
    }

    #[test]
    fn image_formats_are_recognised_and_others_are_not() {
        use gpui::ImageFormat;
        assert_eq!(resp("image/png", b"").image_format(), Some(ImageFormat::Png));
        assert_eq!(resp("image/jpeg", b"").image_format(), Some(ImageFormat::Jpeg));
        assert_eq!(resp("image/jpg", b"").image_format(), Some(ImageFormat::Jpeg));
        assert_eq!(resp("image/gif", b"").image_format(), Some(ImageFormat::Gif));
        assert_eq!(resp("image/webp", b"").image_format(), Some(ImageFormat::Webp));
        assert_eq!(resp("image/svg+xml", b"").image_format(), Some(ImageFormat::Svg));
        assert_eq!(resp("image/bmp", b"").image_format(), Some(ImageFormat::Bmp));
        assert_eq!(resp("text/plain", b"").image_format(), None);
    }

    #[test]
    fn language_and_pretty_follow_the_content_type() {
        assert_eq!(resp("application/json", b"").language(), "json");
        assert_eq!(resp("text/html", b"").language(), "html");
        assert_eq!(resp("application/xml", b"").language(), "html");
        assert_eq!(resp("application/yaml", b"").language(), "yaml");
        assert_eq!(resp("text/plain", b"").language(), "plaintext");

        let pretty = resp("application/json", br#"{"a":[1,2]}"#).pretty();
        assert!(pretty.contains('\n'), "{pretty}");
        // Looks like JSON by its first character but does not parse: returned unchanged.
        assert_eq!(resp("text/plain", b"{not json").pretty(), "{not json");
        assert_eq!(resp("text/plain", b"plain").pretty(), "plain");
        assert!(resp("application/json", b"").is_json());
        assert!(!resp("text/plain", b"").is_json());
        assert_eq!(resp("Application/JSON", b"x").content_type(), "application/json");
        assert_eq!(Response::default().content_type(), "");
    }
}

#[cfg(test)]
mod curl_import_tests {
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
