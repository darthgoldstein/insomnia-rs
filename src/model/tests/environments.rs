//! Environment layers: nested sub-environments, folder environments, the order they merge in, loop safety,
//! and the masking of secret-looking values.
use super::*;

fn env(ws: &mut Workspace, id: &str, parent: Option<&str>, data: &str) {
    ws.environments.push(Environment {
        id: id.into(),
        name: id.into(),
        data: data.into(),
        color: 0,
        private: false,
        parent: parent.map(String::from),
    });
}

fn folder(ws: &mut Workspace, id: &str, parent: Option<&str>) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: id.into(),
        expanded: true,
        kind: ItemKind::Folder,
    });
}

fn request(ws: &mut Workspace, id: &str, parent: Option<&str>) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: id.into(),
        expanded: false,
        kind: ItemKind::Request(Box::default()),
    });
}

#[test]
fn later_layers_win_and_the_base_is_always_first() {
    let mut ws = Workspace::new("w");
    ws.base_env = r#"{"host":"base","only_base":1}"#.into();
    env(&mut ws, "dev", None, r#"{"host":"dev"}"#);
    folder(&mut ws, "f", None);
    ws.folders.insert(
        "f".into(),
        FolderSettings {
            environment: r#"{"host":"folder","from_folder":2}"#.into(),
            ..Default::default()
        },
    );
    request(&mut ws, "r", Some("f"));
    ws.active_env = Some("dev".into());
    let layers = ws.env_layers(Some("r"));
    let merged = merged_layers(layers);
    // The active sub-environment beats the folder, which beats the base.
    assert_eq!(merged["host"], "dev");
    assert_eq!(merged["from_folder"], 2);
    assert_eq!(merged["only_base"], 1);
    // Without a request, the folder layer is not part of the value.
    assert!(merged_layers(ws.env_layers(None))["from_folder"].is_null());
}

#[test]
fn a_nested_sub_environment_merges_its_whole_chain_outermost_first() {
    let mut ws = Workspace::new("w");
    env(&mut ws, "outer", None, r#"{"a":"outer","b":"outer"}"#);
    env(&mut ws, "inner", Some("outer"), r#"{"b":"inner","c":"inner"}"#);
    ws.active_env = Some("inner".into());
    let merged = merged_layers(ws.env_layers(None));
    assert_eq!(
        (merged["a"].as_str(), merged["b"].as_str(), merged["c"].as_str()),
        (Some("outer"), Some("inner"), Some("inner"))
    );
    assert_eq!(ws.env_ancestors("inner"), vec!["outer".to_string()]);
}

#[test]
fn a_loop_in_nested_environments_stops_instead_of_repeating() {
    let mut ws = Workspace::new("w");
    env(&mut ws, "a", Some("b"), r#"{"x":"a"}"#);
    env(&mut ws, "b", Some("a"), r#"{"x":"b"}"#);
    ws.active_env = Some("a".into());
    assert_eq!(ws.env_layers(None).len(), 3, "base, b, a");
    assert_eq!(ws.env_ancestors("a"), vec!["b".to_string()]);
    let self_loop = {
        let mut w = Workspace::new("w");
        env(&mut w, "me", Some("me"), "{}");
        w
    };
    assert!(self_loop.env_ancestors("me").is_empty());
}

#[test]
fn a_missing_parent_or_active_environment_is_ignored() {
    let mut ws = Workspace::new("w");
    ws.base_env = r#"{"k":1}"#.into();
    env(&mut ws, "child", Some("gone"), r#"{"j":2}"#);
    ws.active_env = Some("child".into());
    assert_eq!(merged_layers(ws.env_layers(None)), serde_json::json!({"k":1,"j":2}));
    ws.active_env = Some("nope".into());
    assert_eq!(merged_layers(ws.env_layers(None)), serde_json::json!({"k":1}));
}

#[test]
fn nested_folders_contribute_their_environments_outermost_first() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "outer", None);
    folder(&mut ws, "inner", Some("outer"));
    request(&mut ws, "r", Some("inner"));
    ws.folders.insert(
        "outer".into(),
        FolderSettings {
            environment: r#"{"v":"outer","o":1}"#.into(),
            ..Default::default()
        },
    );
    ws.folders.insert(
        "inner".into(),
        FolderSettings {
            environment: r#"{"v":"inner"}"#.into(),
            ..Default::default()
        },
    );
    let merged = merged_layers(ws.env_layers(Some("r")));
    assert_eq!((merged["v"].as_str(), merged["o"].as_i64()), (Some("inner"), Some(1)));
}

#[test]
fn secret_looking_values_are_found_and_masked_but_short_ones_are_not() {
    let env = serde_json::json!({
        "apiToken": "tok-123456",
        "db_password": "hunter22",
        "api-key": 987654,
        "host": "example.com",
        "private_note": "x",
        "password": "ab",
        "nested": {"token": "not-found-at-top-level"}
    });
    let mut found = secret_values(&env);
    found.sort();
    assert_eq!(
        found,
        vec!["987654".to_string(), "hunter22".to_string(), "tok-123456".to_string()]
    );
    assert_eq!(
        mask_secrets("Authorization: Bearer tok-123456 and hunter22", &found),
        "Authorization: Bearer •••• and ••••"
    );
    assert!(secret_values(&serde_json::json!([1, 2])).is_empty());
}

#[test]
fn a_folder_without_an_environment_adds_no_layer() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "f", None);
    request(&mut ws, "r", Some("f"));
    assert_eq!(ws.env_layers(Some("r")), vec![ws.base_env.as_str()]);
}

#[test]
fn a_chain_deeper_than_the_limit_stops_climbing() {
    let mut ws = Workspace::new("w");
    for i in 0..40 {
        let parent = (i > 0).then(|| format!("e{}", i - 1));
        env(&mut ws, &format!("e{i}"), parent.as_deref(), "{}");
    }
    ws.active_env = Some("e39".into());
    let layers = ws.env_layers(None);
    assert!(layers.len() > 1 && layers.len() < 41, "{}", layers.len());
}
