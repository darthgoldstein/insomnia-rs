//! HTTP engine: builds a request from the model, sends it on a worker thread
//! and returns a `Response` with timing, headers, cookies and a timeline.

mod auth;
mod curl;
mod encoding;
mod filter;
mod request;
mod tags;
#[cfg(test)]
#[cfg(test)]
mod tests;
mod url;

pub use auth::*;
pub use curl::*;
pub use encoding::*;
pub use filter::*;
pub use request::*;
pub use tags::*;
pub use url::*;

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
