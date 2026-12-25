//! Checks added for mutants that `cargo mutants` found surviving the model's own tests (see the nightly workflow).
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

fn item(ws: &mut Workspace, id: &str, parent: Option<&str>, folder: bool) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: id.into(),
        expanded: true,
        kind: if folder {
            ItemKind::Folder
        } else {
            ItemKind::Request(Box::default())
        },
    });
}

#[test]
fn every_body_and_auth_kind_has_its_label() {
    assert_eq!(BodyKind::None.label(), "No Body");
    assert_eq!(BodyKind::Json.label(), "JSON");
    assert_eq!(AuthKind::None.label(), "No Authentication");
    assert_eq!(AuthKind::OAuth2.label(), "OAuth 2.0");
    for k in BodyKind::ALL {
        assert!(!k.label().is_empty(), "{k:?}");
    }
}

#[test]
fn folder_settings_are_empty_only_when_nothing_is_set() {
    assert!(FolderSettings::default().is_empty());
    let set: [fn(&mut FolderSettings); 5] = [
        |f| f.headers.push(Pair::new("X", "1")),
        |f| f.auth.kind = AuthKind::Bearer,
        |f| f.pre_script = "x".into(),
        |f| f.post_script = "x".into(),
        |f| f.environment = "{}".into(),
    ];
    for (n, change) in set.iter().enumerate() {
        let mut f = FolderSettings::default();
        change(&mut f);
        assert!(!f.is_empty(), "setting {n} alone makes the folder non-empty");
    }
}

#[test]
fn a_saved_request_without_the_tls_switch_verifies_certificates() {
    let mut v = serde_json::to_value(RequestData {
        verify_tls: false,
        ..Default::default()
    })
    .expect("serialize");
    v.as_object_mut().expect("object").remove("verify_tls");
    let r: RequestData = serde_json::from_value(v).expect("parse");
    assert!(r.verify_tls);
}

#[test]
fn the_badge_names_the_method_or_protocol() {
    let mut r = RequestData {
        method: "PATCH".into(),
        ..Default::default()
    };
    assert_eq!(r.badge(), "PATCH");
    r.proto = ReqProto::Ws;
    assert_eq!(r.badge(), "WS");
    r.proto = ReqProto::Grpc;
    assert_eq!(r.badge(), "GRPC");
}

#[test]
fn a_request_is_not_a_folder() {
    let mut ws = Workspace::new("w");
    item(&mut ws, "f", None, true);
    item(&mut ws, "r", None, false);
    assert!(ws.item("f").is_some_and(Item::is_folder));
    assert!(!ws.item("r").is_some_and(Item::is_folder));
}

#[test]
fn saved_data_loads_back_from_the_app_data_file() {
    assert!(
        data_path().ends_with("insomnia-rs/data.json"),
        "{}",
        data_path().display()
    );
    let mut d = Data::default();
    d.workspaces.push(Workspace::new("Saved collection"));
    d.save();
    assert!(data_path().exists());
    let (loaded, notice) = Data::load();
    assert!(notice.is_none());
    assert_eq!(loaded.workspaces.len(), 1);
    assert_eq!(loaded.workspaces[0].name, "Saved collection");
}

#[test]
fn backups_are_refreshed_at_most_hourly() {
    assert_eq!(BACKUP_INTERVAL, std::time::Duration::from_secs(3600));
}

#[test]
fn dates_past_2100_follow_the_century_leap_rules() {
    assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00.000Z");
    assert_eq!(iso8601(4_102_444_800), "2100-01-01T00:00:00.000Z");
    assert_eq!(iso8601(4_107_542_400), "2100-03-01T00:00:00.000Z");
    assert_eq!(iso8601(7_258_118_400), "2200-01-01T00:00:00.000Z");
    assert_eq!(iso8601(13_569_465_600), "2400-01-01T00:00:00.000Z");
}

#[test]
fn path_params_are_the_named_segments_of_the_path_only() {
    assert_eq!(
        path_param_names("https://h.test/users/:id/posts/:post_id?x=:no#:frag"),
        vec!["id", "post_id"]
    );
    assert_eq!(path_param_names("h.test/:a/:a/:b-c"), vec!["a", "b-c"]);
    assert!(path_param_names("https://h.test").is_empty());
    assert!(path_param_names("https://h.test/:/x:y/:bad!").is_empty());
}

#[test]
fn environment_ancestors_are_listed_nearest_first_and_stop_at_a_loop() {
    let mut ws = Workspace::new("w");
    env(&mut ws, "a", None, "{}");
    env(&mut ws, "b", Some("a"), "{}");
    env(&mut ws, "c", Some("b"), "{}");
    assert_eq!(ws.env_ancestors("c"), vec!["b", "a"]);
    let mut looped = Workspace::new("w");
    env(&mut looped, "x", Some("y"), "{}");
    env(&mut looped, "y", Some("x"), "{}");
    assert_eq!(looped.env_ancestors("x"), vec!["y"]);
}

#[test]
fn a_very_long_environment_chain_is_cut_at_33() {
    let mut ws = Workspace::new("w");
    env(&mut ws, "e0", None, "{}");
    for n in 1..40 {
        env(
            &mut ws,
            &format!("e{n}"),
            Some(&format!("e{}", n - 1)),
            &format!(r#"{{"n":{n}}}"#),
        );
    }
    assert_eq!(ws.env_ancestors("e39").len(), 33);
    ws.active_env = Some("e39".into());
    // The base layer plus at most 33 environments from the active one upwards.
    assert_eq!(ws.env_layers(None).len(), 1 + 33);
}

#[test]
fn an_empty_folder_environment_adds_no_layer() {
    let mut ws = Workspace::new("w");
    item(&mut ws, "f", None, true);
    item(&mut ws, "r", Some("f"), false);
    ws.folders.insert("f".into(), FolderSettings::default());
    assert_eq!(ws.env_layers(Some("r")).len(), 1);
    ws.folders.get_mut("f").expect("folder").environment = r#"{"k":1}"#.into();
    assert_eq!(ws.env_layers(Some("r")).len(), 2);
}

#[test]
fn a_filtered_tree_keeps_nested_depths() {
    let mut ws = Workspace::new("w");
    item(&mut ws, "outer", None, true);
    item(&mut ws, "inner", Some("outer"), true);
    item(&mut ws, "match-me", Some("inner"), false);
    let depths: Vec<usize> = ws.visible("match").into_iter().map(|(_, d)| d).collect();
    assert_eq!(depths, vec![0, 1, 2]);
}

#[test]
fn removing_another_item_keeps_the_active_request() {
    let mut ws = Workspace::new("w");
    item(&mut ws, "keep", None, false);
    item(&mut ws, "drop", None, false);
    ws.active_request = Some("keep".into());
    ws.remove_item("drop");
    assert_eq!(ws.active_request.as_deref(), Some("keep"));
    ws.remove_item("keep");
    assert_eq!(ws.active_request, None);
}

#[test]
fn path_parameters_are_the_named_colon_segments_of_the_path() {
    assert_eq!(
        path_param_names("https://api.example.com/users/:id/posts/:post_id-x?sort=:no#:frag"),
        ["id", "post_id-x"]
    );
    assert_eq!(
        path_param_names("/a/:id/b/:id"),
        ["id"],
        "a repeated name is listed once"
    );
    assert!(
        path_param_names("https://example.com").is_empty(),
        "no path, no parameters"
    );
    assert!(
        path_param_names("/a/:/b/:x.y/c:d").is_empty(),
        "an empty, dotted or mid-segment name is not one"
    );
    assert_eq!(
        path_param_names("example.com:8080/:v"),
        ["v"],
        "a port is not a parameter"
    );
}

#[test]
fn a_request_proxy_replaces_the_app_proxy_and_its_exceptions() {
    let app = Settings {
        proxy: "http://app:1".into(),
        no_proxy: "localhost".into(),
        ..Settings::default()
    };
    let mut r = RequestData::default();
    let s = r.with_proxy(&app);
    assert_eq!((s.proxy.as_str(), s.no_proxy.as_str()), ("http://app:1", "localhost"));
    r.proxy = Some(" http://own:2 ".into());
    let s = r.with_proxy(&app);
    assert_eq!((s.proxy.as_str(), s.no_proxy.as_str()), ("http://own:2", ""));
    r.proxy = Some(String::new());
    assert_eq!(r.with_proxy(&app).proxy, "", "an empty proxy sends directly");
}
