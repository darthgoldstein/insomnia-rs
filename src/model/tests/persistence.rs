use super::{LoadResult, load_from, write_atomic};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-rs-test-{name}-{}", super::new_id("t")));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn missing_file_is_reported_as_missing() {
    let dir = scratch("missing");
    assert!(matches!(load_from(&dir.join("data.json")), LoadResult::Missing));
}

#[test]
fn valid_file_loads() {
    let dir = scratch("valid");
    let path = dir.join("data.json");
    std::fs::write(&path, serde_json::to_string(&super::Data::default()).unwrap()).unwrap();
    assert!(matches!(load_from(&path), LoadResult::Loaded(_)));
}

#[test]
fn corrupt_file_is_kept_as_a_backup_not_overwritten() {
    let dir = scratch("corrupt");
    let path = dir.join("data.json");
    std::fs::write(&path, "{ this is not json").unwrap();
    match load_from(&path) {
        LoadResult::Corrupt { backup: Some(b), error } => {
            assert!(!error.is_empty());
            assert!(!path.exists(), "the damaged file must be moved away");
            assert_eq!(std::fs::read_to_string(&b).unwrap(), "{ this is not json");
            assert!(
                b.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("data.json.corrupt-")
            );
        }
        other => panic!("expected a kept backup, got {other:?}"),
    }
}

#[test]
fn unreadable_path_is_reported_without_a_backup() {
    let dir = scratch("unreadable");
    match load_from(&dir) {
        LoadResult::Corrupt { backup: None, .. } => {}
        other => panic!("expected corrupt with no backup, got {other:?}"),
    }
}

#[test]
fn atomic_write_replaces_the_file_and_leaves_no_temp_file() {
    let dir = scratch("atomic");
    let path = dir.join("data.json");
    std::fs::write(&path, "old").unwrap();
    write_atomic(&path, b"new contents").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new contents");
    assert!(!path.with_extension("json.tmp").exists());
}
