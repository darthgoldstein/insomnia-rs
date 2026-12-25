//! Pure steps of sending a request: applying script and plugin output to the prepared request,
//! describing responses to scripts, choosing TLS settings, and merging environment changes.
//! Nothing here touches the UI or the network, so each step is tested directly.
use crate::http::{self, Prepared, PreparedBody, Response, Tls};
use crate::model::Workspace;
use crate::script;
use serde_json::{Value, json};

/// Replace the URL, method, headers and body of `prepared` with what a hook returned.
/// A missing field falls back to the current value, except headers, which a hook reply replaces.
pub fn apply_request_json(prepared: &mut Prepared, rq: &Value) {
    prepared.url = rq["url"].as_str().unwrap_or(&prepared.url).to_string();
    prepared.method = rq["method"].as_str().unwrap_or(&prepared.method).to_uppercase();
    prepared.headers = rq["headers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|h| {
                    (
                        h[0].as_str().unwrap_or("").to_string(),
                        h[1].as_str().unwrap_or("").to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(b) = rq["body"].as_str()
        && b != http::body_text(&prepared.body)
    {
        prepared.body = PreparedBody::Raw(b.to_string());
    }
}

/// The request as scripts see it.
pub fn request_snapshot(prepared: &Prepared) -> Value {
    script::request_json(
        &prepared.url,
        &prepared.method,
        &prepared.headers,
        &http::body_text(&prepared.body),
    )
}

/// The response as scripts and plugins see it.
pub fn response_snapshot(res: &Response) -> Value {
    json!({
        "code": res.status,
        "status": res.status_text,
        "time": res.elapsed_ms as u64,
        "size": res.size,
        "headers": res.headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "body": res.text(),
    })
}

/// The workspace's CA certificate and the client certificate that matches `url`'s host.
pub fn tls_for(ws: Option<&Workspace>, url: &str) -> Tls {
    let host = http::host_of(url);
    Tls {
        skip_verify: false,
        ca: ws.map(|w| w.ca_cert.clone()).unwrap_or_default(),
        client: ws.and_then(|w| {
            w.client_certs
                .iter()
                .find(|c| c.enabled && !c.cert.is_empty() && http::host_matches(&c.host, &host))
                .map(|c| crate::tls::ClientFiles {
                    cert: c.cert.clone(),
                    key: c.key.clone(),
                    passphrase: c.passphrase.clone(),
                })
        }),
    }
}

/// The keys a script changed or removed, given the environment before and after it ran.
/// `None` when nothing changed or either side is not an object.
pub fn env_changes(before: &Value, after: &Value) -> Option<(Vec<(String, Value)>, Vec<String>)> {
    let (b, a) = (before.as_object()?, after.as_object()?);
    let changed: Vec<(String, Value)> = a
        .iter()
        .filter(|(k, v)| b.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let removed: Vec<String> = b.keys().filter(|k| !a.contains_key(*k)).cloned().collect();
    (!changed.is_empty() || !removed.is_empty()).then_some((changed, removed))
}

/// Apply environment changes to the JSON object stored as `text`, returning the new pretty-printed text.
/// Text that is not an object is treated as empty.
pub fn merge_env_text(text: &str, changed: Vec<(String, Value)>, removed: Vec<String>) -> String {
    let mut obj = serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    for (k, v) in changed {
        obj.insert(k, v);
    }
    for k in removed {
        obj.remove(&k);
    }
    serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_else(|_| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::PreparedBody;
    use crate::model::{ClientCert, Workspace};

    fn prepared() -> Prepared {
        Prepared {
            method: "GET".into(),
            url: "https://a.io/x".into(),
            headers: vec![("A".into(), "1".into())],
            body: PreparedBody::Raw("old".into()),
            digest: None,
            oauth: None,
        }
    }

    #[test]
    fn hook_output_replaces_every_field_it_names() {
        let mut p = prepared();
        apply_request_json(
            &mut p,
            &json!({"url": "https://b.io", "method": "post", "headers": [["X", "2"], ["Y"]], "body": "new"}),
        );
        assert_eq!(p.url, "https://b.io");
        assert_eq!(p.method, "POST");
        assert_eq!(p.headers, vec![("X".into(), "2".into()), ("Y".into(), String::new())]);
        assert!(matches!(&p.body, PreparedBody::Raw(b) if b == "new"));
    }

    #[test]
    fn missing_fields_keep_their_values_but_headers_are_replaced() {
        let mut p = prepared();
        apply_request_json(&mut p, &json!({}));
        assert_eq!(p.url, "https://a.io/x");
        assert_eq!(p.method, "GET");
        assert!(p.headers.is_empty());
        assert!(matches!(&p.body, PreparedBody::Raw(b) if b == "old"));
    }

    #[test]
    fn an_unchanged_body_is_not_rewritten() {
        let mut p = prepared();
        apply_request_json(&mut p, &json!({"body": "old"}));
        assert!(matches!(&p.body, PreparedBody::Raw(b) if b == "old"));
    }

    #[test]
    fn request_snapshot_matches_the_script_shape() {
        let snap = request_snapshot(&prepared());
        assert_eq!(snap["url"], "https://a.io/x");
        assert_eq!(snap["headers"][0][0], "A");
        assert_eq!(snap["body"], "old");
    }

    #[test]
    fn response_snapshot_carries_status_headers_and_body() {
        let res = Response {
            status: 201,
            status_text: "Created".into(),
            headers: vec![("K".into(), "v".into())],
            body: b"hi".to_vec(),
            elapsed_ms: 12,
            size: 2,
            ..Default::default()
        };
        let snap = response_snapshot(&res);
        assert_eq!(snap["code"], 201);
        assert_eq!(snap["status"], "Created");
        assert_eq!(snap["time"], 12);
        assert_eq!(snap["size"], 2);
        assert_eq!(snap["headers"][0][1], "v");
        assert_eq!(snap["body"], "hi");
    }

    #[test]
    fn tls_uses_only_enabled_client_certs_for_matching_hosts() {
        let mut w = Workspace::new("W");
        w.ca_cert = "CA".into();
        let cert = |host: &str, enabled: bool| ClientCert {
            host: host.into(),
            cert: "C".into(),
            key: "K".into(),
            enabled,
            ..Default::default()
        };
        w.client_certs = vec![cert("other.io", true), cert("a.io", false), cert("a.io", true)];
        let tls = tls_for(Some(&w), "https://a.io/x");
        assert_eq!(tls.ca, "CA");
        assert_eq!(tls.client, Some(crate::tls::ClientFiles::new("C", "K")));
        assert!(tls_for(Some(&w), "https://nowhere.io").client.is_none());
        let none = tls_for(None, "https://a.io");
        assert!(none.ca.is_empty() && none.client.is_none());
    }

    #[test]
    fn env_changes_report_only_real_differences() {
        assert!(env_changes(&json!({"a": 1}), &json!({"a": 1})).is_none());
        assert!(env_changes(&json!([1]), &json!({})).is_none());
        let (changed, removed) = env_changes(&json!({"a": 1, "b": 2}), &json!({"a": 9, "c": 3})).unwrap();
        assert_eq!(changed.len(), 2);
        assert_eq!(removed, vec!["b".to_string()]);
    }

    #[test]
    fn env_text_merges_sets_and_removals() {
        let out = merge_env_text(
            r#"{"a":1,"b":2}"#,
            vec![("a".into(), json!(5)), ("c".into(), json!("x"))],
            vec!["b".into()],
        );
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v, json!({"a": 5, "c": "x"}));
    }

    #[test]
    fn env_text_that_is_not_an_object_starts_empty() {
        let out = merge_env_text("not json", vec![("k".into(), json!(true))], vec![]);
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), json!({"k": true}));
    }
}
