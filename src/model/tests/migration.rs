//! Files written by older builds: fields added since then must fall back to their defaults, and nothing
//! that was there before may be dropped.

use super::{Data, LoadResult, load_from};
use serde_json::Value;

/// Remove every key with one of these names, at any depth, to mimic a file from before those fields existed.
fn strip(v: &mut Value, names: &[&str]) {
    match v {
        Value::Object(m) => {
            for n in names {
                m.remove(*n);
            }
            for child in m.values_mut() {
                strip(child, names);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|c| strip(c, names)),
        _ => {}
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-rs-migration-{name}-{}", super::new_id("t")));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn current_file_with_request_and_settings() -> Value {
    let mut d = Data::default();
    let mut w = super::Workspace::new("Old");
    w.items.push(super::Item {
        id: "req_1".into(),
        parent: None,
        name: "Request".into(),
        expanded: false,
        kind: super::ItemKind::Request(Box::new(super::RequestData {
            method: "POST".into(),
            url: "https://a.test/x".into(),
            ..super::RequestData::default()
        })),
    });
    d.workspaces.push(w);
    serde_json::to_value(&d).expect("serialise")
}

#[test]
fn a_file_without_the_protocol_and_grpc_fields_loads_with_defaults() {
    let mut v = current_file_with_request_and_settings();
    strip(
        &mut v,
        &["proto", "grpc_proto", "grpc_method", "pre_script", "post_script"],
    );
    let dir = scratch("requests");
    let path = dir.join("data.json");
    std::fs::write(&path, v.to_string()).expect("write");

    let LoadResult::Loaded(d) = load_from(&path) else {
        panic!("an older file loads");
    };
    let item = &d.workspaces[0].items[0];
    assert_eq!(item.name, "Request", "nothing that was stored is dropped");
    let super::ItemKind::Request(r) = &item.kind else {
        panic!("still a request")
    };
    assert_eq!(r.method, "POST");
    assert_eq!(r.url, "https://a.test/x");
    assert_eq!(r.proto, super::ReqProto::Http, "old requests are plain HTTP");
    assert!(r.grpc_proto.is_empty() && r.grpc_method.is_empty());
    assert!(r.pre_script.is_empty() && r.post_script.is_empty());
}

#[test]
fn a_file_without_the_theme_setting_loads_with_the_default_theme() {
    let mut v = current_file_with_request_and_settings();
    strip(&mut v, &["theme"]);
    let dir = scratch("theme");
    let path = dir.join("data.json");
    std::fs::write(&path, v.to_string()).expect("write");

    let LoadResult::Loaded(d) = load_from(&path) else {
        panic!("an older file loads");
    };
    assert_eq!(d.settings.theme, super::Settings::default().theme);
}

#[test]
fn a_file_missing_every_optional_section_still_loads() {
    let dir = scratch("sparse");
    let path = dir.join("data.json");
    std::fs::write(&path, r#"{"workspaces":[{"id":"w","name":"Sparse"}]}"#).expect("write");
    let result = load_from(&path);
    let LoadResult::Loaded(d) = result else {
        panic!(
            "a sparse file loads: {}",
            match &result {
                LoadResult::Corrupt { error, .. } => error.clone(),
                _ => "?".into(),
            }
        );
    };
    assert_eq!(d.workspaces[0].name, "Sparse");
    assert!(d.workspaces[0].items.is_empty());
}
