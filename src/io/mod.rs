// Importers build a request up field by field as they meet each key; struct-init syntax would obscure that.
#![allow(clippy::field_reassign_with_default)]
//! Import / export in the Insomnia v4 export format (plus raw curl import).

mod data_file;
mod har;
mod insomnia;
mod legacy;
mod openapi;
mod postman;
#[cfg(test)]
mod tests;

pub use data_file::*;
pub use har::*;
pub use insomnia::*;
pub use legacy::postman_environment;
use legacy::postman_environment_value;
pub use openapi::*;
pub use postman::*;

use crate::model::*;
use serde_json::{Value, json};

pub(crate) fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

pub(crate) fn pairs(v: &Value, k: &str) -> Vec<Pair> {
    v.get(k)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|p| Pair {
                    id: new_id("pair"),
                    name: s(p, "name"),
                    value: s(p, "value"),
                    enabled: !p.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false),
                    description: s(p, "description"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse JSON, falling back to YAML.
pub(crate) fn parse_any(text: &str) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(v);
    }
    serde_yaml_ng::from_str::<Value>(text).map_err(|e| format!("Not valid JSON or YAML: {e}"))
}

/// Entry point used by the app: detects the format and converts.
pub fn import_any(text: &str) -> Result<Vec<Workspace>, String> {
    let t = text.trim();
    if t.starts_with("curl") {
        return import(t);
    }
    let v = parse_any(t)?;
    // The text is parsed once here; each importer below works on the parsed value.
    if let Some(upgraded) = legacy::upgrade_legacy_insomnia(&v) {
        return import_value(&upgraded, true);
    }
    if let Some(env) = postman_environment_value(&v) {
        let mut w = Workspace::new(&env.name);
        w.environments.push(env);
        return Ok(vec![w]);
    }
    if v.get("_type").and_then(|x| x.as_str()) == Some("export") || v.get("resources").is_some() {
        return import_value(&v, true);
    }
    if v["info"]["schema"]
        .as_str()
        .map(|x| x.contains("postman"))
        .unwrap_or(false)
        || (v.get("item").is_some() && v.get("info").is_some())
    {
        return import_postman(&v);
    }
    if v["log"]["entries"].is_array() || is_har_fragment(&v) {
        return import_har(&v);
    }
    if v.get("openapi").is_some() || v.get("swagger").is_some() {
        return import_openapi(&v);
    }
    Err(
        "Unrecognised format. Supported: Insomnia v1 to v4, Postman v2.1 and environments, HAR, OpenAPI/Swagger (JSON or YAML) and cURL."
            .into(),
    )
}
