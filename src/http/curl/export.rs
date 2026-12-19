//! Writes a prepared request as a cURL command.

use super::*;

pub(crate) fn shell_quote(s: &str) -> String {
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
        PreparedBody::File(path) => parts.push(format!("--data-binary {}", shell_quote(&format!("@{path}")))),
    }
    parts.join(" \\\n  ")
}
