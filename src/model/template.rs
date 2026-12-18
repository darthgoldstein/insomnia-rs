//! Environment variable interpolation and path parameter parsing.

use super::*;

pub(crate) fn lookup(v: &serde_json::Value, path: &str) -> Option<String> {
    let mut cur = v;
    for part in path.split('.') {
        let part = part.trim();
        if part.is_empty() {
            return None;
        }
        cur = match cur {
            serde_json::Value::Object(m) => m.get(part)?,
            serde_json::Value::Array(a) => a.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(match cur {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    })
}

/// Merge base environment with the sub environment (sub wins, shallow merge like Insomnia).
pub fn merged_env(base: &str, sub: Option<&str>) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for src in [Some(base), sub].into_iter().flatten() {
        if let Ok(serde_json::Value::Object(m)) = serde_json::from_str::<serde_json::Value>(src) {
            for (k, v) in m {
                out.insert(k, v);
            }
        }
    }
    serde_json::Value::Object(out)
}

/// Replace `{{ _.name }}`, `{{ name }}` and a small set of `{% tag %}`s.
pub fn interpolate(input: &str, env: &serde_json::Value) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    loop {
        let var = rest.find("{{");
        let tag = rest.find("{%");
        let (start, is_tag) = match (var, tag) {
            (None, None) => break,
            (Some(a), None) => (a, false),
            (None, Some(b)) => (b, true),
            (Some(a), Some(b)) => {
                if a <= b {
                    (a, false)
                } else {
                    (b, true)
                }
            }
        };
        let close = if is_tag { "%}" } else { "}}" };
        let Some(end_rel) = rest[start + 2..].find(close) else {
            break;
        };
        let inner = rest[start + 2..start + 2 + end_rel].trim();
        out.push_str(&rest[..start]);
        let replacement = if is_tag { eval_tag(inner) } else { eval_var(inner, env) };
        match replacement {
            Some(r) => out.push_str(&r),
            None => out.push_str(&rest[start..start + 2 + end_rel + 2]),
        }
        rest = &rest[start + 2 + end_rel + 2..];
    }
    out.push_str(rest);
    out
}

pub(crate) fn eval_var(inner: &str, env: &serde_json::Value) -> Option<String> {
    let path = inner.strip_prefix("_.").unwrap_or(inner);
    lookup(env, path)
}

pub(crate) fn eval_tag(inner: &str) -> Option<String> {
    let name = inner.split_whitespace().next()?;
    match name {
        "uuid" => Some(uuid::Uuid::new_v4().to_string()),
        "now" => {
            let secs = now_secs();
            if inner.contains("millis") {
                Some(format!("{}", secs * 1000))
            } else if inner.contains("unix") {
                Some(secs.to_string())
            } else {
                Some(iso8601(secs))
            }
        }
        "timestamp" => Some(now_secs().to_string()),
        _ => None,
    }
}

pub fn path_param_names(url: &str) -> Vec<String> {
    let after_scheme = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let path = match after_scheme.find('/') {
        Some(i) => &after_scheme[i..],
        None => return vec![],
    };
    let path = path.split(['?', '#']).next().unwrap_or("");
    let mut out: Vec<String> = vec![];
    for seg in path.split('/') {
        if let Some(n) = seg.strip_prefix(':')
            && !n.is_empty()
            && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            && !out.iter().any(|i| i == n)
        {
            out.push(n.to_string());
        }
    }
    out
}
