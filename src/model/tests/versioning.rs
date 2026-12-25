use super::{Cookie, LoadResult, Workspace, load_from};
use crate::model::storage::decode;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-rs-test-{name}-{}", super::new_id("t")));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn legacy_file_without_a_version_loads_and_is_upgraded_on_save() {
    let dir = scratch("legacy");
    let path = dir.join("data.json");
    std::fs::write(&path, r#"{"workspaces":[],"settings":{},"cookies":[]}"#).ok();
    let LoadResult::Loaded(d) = load_from(&path) else {
        panic!("legacy file should load");
    };
    d.save_to(&path);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text.contains(&format!("\"format_version\": {}", super::FORMAT_VERSION)),
        "saved file records its version: {text}"
    );
}

#[test]
fn file_from_a_newer_build_is_moved_aside_not_loaded() {
    let dir = scratch("newer");
    let path = dir.join("data.json");
    std::fs::write(
        &path,
        r#"{"format_version": 99, "workspaces":[],"settings":{},"cookies":[]}"#,
    )
    .ok();
    match load_from(&path) {
        LoadResult::Corrupt { backup, error } => {
            assert!(error.contains("newer version"), "{error}");
            assert!(backup.is_some_and(|b| b.exists()));
        }
        other => panic!("expected Corrupt, got {other:?}"),
    }
    assert!(!path.exists());
}

#[test]
fn save_then_load_round_trips() {
    let dir = scratch("roundtrip");
    let path = dir.join("data.json");
    let mut d = super::Data::default();
    d.settings.user_agent = "roundtrip-test".into();
    d.save_to(&path);
    let LoadResult::Loaded(back) = load_from(&path) else {
        panic!("saved file should load");
    };
    assert_eq!(back.settings.user_agent, "roundtrip-test");
}

#[test]
fn backups_rotate_and_keep_only_the_newest_three() {
    let dir = scratch("rotate");
    let path = dir.join("data.json");
    let zero = std::time::Duration::ZERO;
    for n in 1..=4 {
        std::fs::write(&path, format!("v{n}")).ok();
        super::rotate_backups(&path, zero);
    }
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    assert_eq!(read("data.json.bak1"), "v4");
    assert_eq!(read("data.json.bak2"), "v3");
    assert_eq!(read("data.json.bak3"), "v2");
    assert!(!dir.join("data.json.bak4").exists());
}

#[test]
fn backup_is_skipped_when_recent() {
    let dir = scratch("recent");
    let path = dir.join("data.json");
    std::fs::write(&path, "a").ok();
    super::rotate_backups(&path, std::time::Duration::ZERO);
    std::fs::write(&path, "b").ok();
    super::rotate_backups(&path, std::time::Duration::from_secs(3600));
    assert!(!dir.join("data.json.bak2").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("data.json.bak1")).unwrap_or_default(),
        "a"
    );
}

#[test]
fn a_format_1_file_gives_every_collection_a_copy_of_the_old_cookie_jar() {
    let text = r#"{"format_version": 1, "settings": {},
      "cookies": [{"domain": "a.test", "path": "/", "name": "sid", "value": "1"}],
      "workspaces": [
        {"id": "w1", "name": "One", "active_env": null, "active_request": null},
        {"id": "w2", "name": "Two", "active_env": null, "active_request": null,
         "cookies": [{"domain": "b.test", "path": "/", "name": "own", "value": "2"}]}
      ]}"#;
    let d = decode(text).expect("decodes");
    assert_eq!(d.workspaces[0].cookies.len(), 1);
    assert_eq!(d.workspaces[0].cookies[0].name, "sid");
    assert_eq!(
        d.workspaces[1].cookies[0].name, "own",
        "a jar that is already there is kept"
    );
    let empty = decode(
        r#"{"format_version": 1, "settings": {}, "cookies": [],
      "workspaces": [{"id": "w", "name": "W", "active_env": null, "active_request": null}]}"#,
    )
    .unwrap();
    assert!(empty.workspaces[0].cookies.is_empty());
}

#[test]
fn the_git_copy_of_a_collection_leaves_its_cookies_out() {
    let mut w = Workspace::new("W");
    w.cookies.push(Cookie {
        domain: "a.test".into(),
        path: "/".into(),
        name: "sid".into(),
        value: "secret".into(),
    });
    assert!(w.shared_copy().cookies.is_empty());
}
