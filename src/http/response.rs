//! The response record and status text lookup.

use super::*;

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
    /// The request body as it was sent (a file body is shown as its path). Shown by the console's full-bytes view.
    pub sent_body: Vec<u8>,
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
