//! The response record and status text lookup.

use super::*;

/// An image format the response preview can show. The view maps it to gpui's own type, so this module stays
/// free of UI types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
    Gif,
    Webp,
    Svg,
    Bmp,
}

#[derive(Clone, Debug, Default)]
pub struct Response {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    /// The body when it is small enough to keep in memory. A larger body is in `body_file` instead.
    pub body: Vec<u8>,
    /// Where a large body was written. Read it with [`Response::body_bytes`].
    pub body_file: Option<std::path::PathBuf>,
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
    /// The whole body. A spilled body is read from its file; a file that cannot be read gives no bytes.
    pub fn body_bytes(&self) -> std::borrow::Cow<'_, [u8]> {
        match &self.body_file {
            Some(path) => std::borrow::Cow::Owned(std::fs::read(path).unwrap_or_default()),
            None => std::borrow::Cow::Borrowed(&self.body),
        }
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body_bytes()).into_owned()
    }
    pub fn content_type(&self) -> String {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.to_lowercase())
            .unwrap_or_default()
    }
    /// The image kind named by the content type, or `None` when the body is not an image the preview can show.
    pub fn image_kind(&self) -> Option<ImageKind> {
        let ct = self.content_type();
        Some(if ct.contains("image/png") {
            ImageKind::Png
        } else if ct.contains("image/jpeg") || ct.contains("image/jpg") {
            ImageKind::Jpeg
        } else if ct.contains("image/gif") {
            ImageKind::Gif
        } else if ct.contains("image/webp") {
            ImageKind::Webp
        } else if ct.contains("image/svg") {
            ImageKind::Svg
        } else if ct.contains("image/bmp") {
            ImageKind::Bmp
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
