//! Secrets leave `data.json` for the secret store and come back on load; with no store they stay in the file.

use super::*;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rustomnia-secrets-{name}-{}", std::process::id()));
    crate::test_util::remove_tree(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.join("data.json")
}

fn auth(kind: AuthKind, a: &str, b: &str, c: &str, f: &str) -> Auth {
    Auth {
        kind,
        a: a.into(),
        b: b.into(),
        c: c.into(),
        f: f.into(),
        ..Auth::default()
    }
}

fn request(id: &str, a: Auth, proxy: Option<&str>) -> Item {
    Item {
        id: id.into(),
        parent: None,
        name: id.into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(RequestData {
            auth: a,
            proxy: proxy.map(String::from),
            ..RequestData::default()
        })),
    }
}

/// Data with one secret of every kind, each value starting with `S3CRET`.
fn sample() -> Data {
    let mut w = Workspace::new("W");
    w.id = "wrk_1".into();
    w.items = vec![
        request("req_basic", auth(AuthKind::Basic, "ann", "S3CRET-basic", "", ""), None),
        request(
            "req_bearer",
            auth(AuthKind::Bearer, "", "S3CRET-token", "Bearer", ""),
            None,
        ),
        request(
            "req_oauth",
            auth(
                AuthKind::OAuth2,
                "https://auth",
                "client-id",
                "S3CRET-client",
                "S3CRET-pass",
            ),
            Some("http://bob:S3CRET-proxy@proxy:8080"),
        ),
        request(
            "req_open",
            auth(AuthKind::None, "", "", "", ""),
            Some("http://proxy:8080"),
        ),
    ];
    w.folders.insert(
        "fld_1".into(),
        FolderSettings {
            auth: auth(AuthKind::ApiKey, "X-Key", "S3CRET-header-value", "header", ""),
            ..FolderSettings::default()
        },
    );
    w.client_certs.push(ClientCert {
        id: "crt_1".into(),
        cert: "/c.p12".into(),
        passphrase: "S3CRET-pfx".into(),
        enabled: true,
        ..ClientCert::default()
    });
    w.environments = vec![
        Environment {
            id: "env_private".into(),
            name: "Mine".into(),
            data: r#"{"token": "S3CRET-env"}"#.into(),
            color: 0,
            private: true,
            parent: None,
        },
        Environment {
            id: "env_shared".into(),
            name: "Shared".into(),
            data: r#"{"host": "api.test"}"#.into(),
            color: 0,
            private: false,
            parent: None,
        },
    ];
    let mut d = Data {
        workspaces: vec![w],
        ..Data::default()
    };
    d.settings.proxy = "http://u:S3CRET-global@proxy:3128".into();
    d
}

#[test]
fn every_kind_of_secret_is_split_out_and_merged_back() {
    let d = sample();
    let (scrubbed, map) = split(&d);
    let text = serde_json::to_string(&scrubbed).unwrap();
    assert!(!text.contains("S3CRET"), "{text}");
    assert_eq!(map.len(), 9, "{map:?}");
    assert!(text.contains("client-id"), "an OAuth client id is not a secret");
    assert!(text.contains("http://proxy:8080"), "a proxy without a password stays");
    assert!(text.contains("api.test"), "a shared environment stays");
    assert!(text.contains("ann"), "a user name stays");

    let mut back = scrubbed;
    merge(&mut back, &map);
    assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(&d).unwrap());
    assert!(any(&d) && !any(&Data::default()));
}

#[test]
fn a_saved_file_holds_no_secrets_and_loading_puts_them_back() {
    let path = scratch("roundtrip");
    let store = Memory::default();
    let d = sample();
    d.save_with(&path, &store);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("S3CRET"), "{text}");
    assert!(text.contains("\"secrets_in_store\": true"));

    let LoadResult::Loaded(mut loaded) = load_from(&path) else {
        panic!("loads")
    };
    assert!(loaded.load_secrets(&store).is_none());
    loaded.secrets_in_store = false;
    assert_eq!(
        serde_json::to_value(&*loaded).unwrap(),
        serde_json::to_value(&d).unwrap()
    );
}

#[test]
fn with_no_secret_store_the_secrets_stay_in_the_file() {
    let path = scratch("no-store");
    let broken = Memory {
        broken: true,
        ..Memory::default()
    };
    sample().save_with(&path, &broken);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("S3CRET-basic"));
    assert!(!text.contains("secrets_in_store"));
    let LoadResult::Loaded(mut loaded) = load_from(&path) else {
        panic!("loads")
    };
    assert!(
        loaded.load_secrets(&broken).is_none(),
        "a file with its own secrets does not need the store"
    );
}

#[test]
fn a_store_that_fails_at_load_is_reported_and_left_untouched() {
    let path = scratch("fails-at-load");
    let store = Memory::default();
    sample().save_with(&path, &store);
    let saved = store.entries.lock().unwrap().clone();

    let broken = Memory {
        broken: true,
        ..Memory::default()
    };
    let LoadResult::Loaded(mut loaded) = load_from(&path) else {
        panic!("loads")
    };
    let notice = loaded.load_secrets(&broken).expect("a notice");
    assert!(
        notice.contains("could not be read from the system secret store"),
        "{notice}"
    );
    assert!(loaded.secrets_unavailable.is_some());

    // A token typed while the store is out of reach is kept in the file; the store keeps its own copies.
    if let ItemKind::Request(r) = &mut loaded.workspaces[0].items[1].kind {
        r.auth.b = "typed-meanwhile".into();
    }
    loaded.save_with(&path, &store);
    assert_eq!(*store.entries.lock().unwrap(), saved, "the store is not overwritten");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("typed-meanwhile") && text.contains("\"secrets_in_store\": true"));

    // Once the store is back, the file's value wins and the rest comes from the store.
    let LoadResult::Loaded(mut again) = load_from(&path) else {
        panic!("loads")
    };
    assert!(again.load_secrets(&store).is_none());
    let auth_b = |d: &Data, i: usize| d.workspaces[0].items[i].req().map(|r| r.auth.b.clone()).unwrap();
    assert_eq!(auth_b(&again, 1), "typed-meanwhile");
    assert_eq!(auth_b(&again, 0), "S3CRET-basic");
}

#[test]
fn long_secrets_are_split_into_parts_and_old_parts_removed() {
    let store = Memory::default();
    let mut big = BTreeMap::new();
    big.insert("k".to_string(), "x".repeat(PART * 3));
    save_map(&store, &big).unwrap();
    assert_eq!(store.get(COUNT).unwrap().as_deref(), Some("4"));
    assert_eq!(load_map(&store).unwrap(), big);

    let mut small = BTreeMap::new();
    small.insert("k".to_string(), "short".to_string());
    save_map(&store, &small).unwrap();
    assert_eq!(store.get(COUNT).unwrap().as_deref(), Some("1"));
    assert!(store.get("secrets-1").unwrap().is_none(), "old parts are removed");
    assert_eq!(load_map(&store).unwrap(), small);
    assert!(load_map(&Memory::default()).unwrap().is_empty());
}

/// Counts writes, to show that an unchanged save does not write again.
#[derive(Debug, Default)]
struct Counting {
    inner: Memory,
    writes: std::sync::atomic::AtomicUsize,
}

impl SecretStore for Counting {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        self.inner.get(account)
    }
    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.set(account, value)
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        self.inner.delete(account)
    }
}

#[test]
fn saving_unchanged_secrets_does_not_write_them_again() {
    let path = scratch("unchanged");
    let store = Counting::default();
    let mut d = sample();
    d.save_with(&path, &store);
    let first = store.writes.load(std::sync::atomic::Ordering::SeqCst);
    assert!(first > 0);
    d.workspaces[0].name = "Renamed".into();
    d.save_with(&path, &store);
    assert_eq!(
        store.writes.load(std::sync::atomic::Ordering::SeqCst),
        first,
        "no secret changed"
    );
    d.settings.proxy = "http://u:new@proxy:1".into();
    d.save_with(&path, &store);
    assert!(store.writes.load(std::sync::atomic::Ordering::SeqCst) > first);
}

#[test]
fn a_damaged_store_entry_is_reported() {
    let store = Memory::default();
    store.set(COUNT, "two").unwrap();
    assert!(load_map(&store).unwrap_err().contains("unreadable"));
    store.set(COUNT, "2").unwrap();
    store.set("secrets-0", "{").unwrap();
    assert!(load_map(&store).unwrap_err().contains("part 1"));
    store.set("secrets-1", "nope").unwrap();
    assert!(
        load_map(&store)
            .unwrap_err()
            .contains("secrets in the secret store are unreadable")
    );
    store.delete("secrets-1").unwrap();
    store.delete("secrets-9").unwrap();
}

fn plain_file() -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "format_version": FORMAT_VERSION,
        "workspaces": serde_json::to_value(&sample().workspaces).unwrap(),
        "settings": serde_json::to_value(&sample().settings).unwrap(),
    }))
    .unwrap()
}

#[test]
fn an_older_file_with_plain_secrets_is_moved_to_the_store() {
    let path = scratch("migrate");
    // A file as an older build wrote it, with the secrets in plain text.
    std::fs::write(&path, plain_file()).unwrap();
    let store = Memory::default();
    let LoadResult::Loaded(mut loaded) = load_from(&path) else {
        panic!("loads")
    };
    assert!(loaded.load_secrets(&store).is_none());
    assert!(any(&loaded), "the plain secrets are loaded as they were");
    loaded.save_with(&path, &store);
    for n in ["data.json", "data.json.bak1", "data.json.bak2", "data.json.bak3"] {
        if let Ok(text) = std::fs::read_to_string(path.with_file_name(n)) {
            assert!(!text.contains("S3CRET"), "{n} still holds a secret");
        }
    }
    assert_eq!(load_map(&store).unwrap().len(), 9);
}

#[test]
fn backups_with_plain_secrets_are_scrubbed_and_others_left_alone() {
    let path = scratch("scrub");
    let bak = |n: u32| path.with_file_name(format!("data.json.bak{n}"));
    std::fs::write(bak(1), plain_file()).unwrap();
    std::fs::write(bak(2), "not json").unwrap();
    let clean = serde_json::to_string(&serde_json::json!({"format_version": FORMAT_VERSION})).unwrap();
    std::fs::write(bak(3), &clean).unwrap();
    scrub_backups(&path);
    let first = std::fs::read_to_string(bak(1)).unwrap();
    assert!(
        !first.contains("S3CRET") && first.contains("\"secrets_in_store\": true"),
        "{first}"
    );
    assert_eq!(std::fs::read_to_string(bak(2)).unwrap(), "not json");
    assert_eq!(std::fs::read_to_string(bak(3)).unwrap(), clean);
}

#[test]
fn a_broken_memory_store_refuses_every_call() {
    let broken = Memory {
        broken: true,
        ..Memory::default()
    };
    assert!(broken.set("a", "b").is_err());
    assert!(broken.delete("a").is_err());
    assert!(save_map(&broken, &BTreeMap::new()).is_err());
    assert!(
        std::ptr::eq(store(), store()),
        "the same store serves every call on a thread"
    );
}

#[test]
fn proxy_passwords_are_found_in_the_address() {
    assert!(proxy_has_password("http://u:p@h:1"));
    assert!(proxy_has_password("u:p@h:1"));
    assert!(!proxy_has_password("http://h:1/path@x"));
    assert!(!proxy_has_password(""));
}

#[test]
fn the_system_store_reports_a_missing_service_as_an_error_not_a_crash() {
    // Whatever the machine offers, a read either answers or fails with a message.
    match System.get("rustomnia-test-entry-that-does-not-exist") {
        Ok(v) => assert!(v.is_none()),
        Err(e) => assert!(!e.is_empty()),
    }
}

#[test]
fn a_portable_copy_stores_its_secrets_under_a_name_of_its_own() {
    assert_eq!(service_for(None), SERVICE);
    let dir = std::env::temp_dir().join(format!("rustomnia-portable-secrets-{}", new_id("t")));
    let name = service_for(Some(&dir));
    assert!(name.starts_with("rustomnia-portable-"), "{name}");
    assert_eq!(service_for(Some(&dir)), name, "the same folder keeps its name");
    let other = dir.join("second");
    assert_ne!(service_for(Some(&other)), name, "another copy has another name");
    crate::test_util::remove_tree(&dir);
}

#[test]
fn a_broken_store_refuses_every_call() {
    let store = Memory {
        entries: Default::default(),
        broken: true,
    };
    assert!(store.get("a").is_err());
    assert!(store.set("a", "b").is_err());
    assert!(store.delete("a").is_err());
}
