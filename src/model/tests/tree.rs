use super::*;

fn folder(ws: &mut Workspace, id: &str, parent: Option<&str>) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: format!("folder {id}"),
        expanded: true,
        kind: ItemKind::Folder,
    });
}

fn request(ws: &mut Workspace, id: &str, parent: Option<&str>, url: &str) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: format!("request {id}"),
        expanded: false,
        kind: ItemKind::Request(Box::new(RequestData {
            url: url.into(),
            method: "GET".into(),
            params: vec![Pair::new("q", "1")],
            ..Default::default()
        })),
    });
}

fn sample() -> Workspace {
    let mut ws = Workspace::new("t");
    folder(&mut ws, "f1", None);
    request(&mut ws, "r1", Some("f1"), "https://x/a");
    folder(&mut ws, "f2", Some("f1"));
    request(&mut ws, "r2", Some("f2"), "https://x/b");
    request(&mut ws, "r3", None, "https://x/c");
    ws
}

#[test]
fn visible_lists_depth_first_and_respects_collapsed_folders() {
    let mut ws = sample();
    let ids = |v: Vec<(usize, usize)>, ws: &Workspace| -> Vec<(String, usize)> {
        v.into_iter().map(|(i, d)| (ws.items[i].id.clone(), d)).collect()
    };
    let all = ids(ws.visible(""), &ws);
    assert_eq!(
        all,
        vec![
            ("f1".into(), 0),
            ("r1".into(), 1),
            ("f2".into(), 1),
            ("r2".into(), 2),
            ("r3".into(), 0)
        ]
    );
    ws.item_mut("f1").unwrap().expanded = false;
    assert_eq!(ids(ws.visible(""), &ws).len(), 2);
}

#[test]
fn filter_keeps_ancestors_of_matches_and_is_case_insensitive() {
    let ws = sample();
    let names: Vec<String> = ws
        .visible("  R2 ")
        .iter()
        .map(|(i, _)| ws.items[*i].id.clone())
        .collect();
    assert_eq!(names, vec!["f1", "f2", "r2"]);
    assert!(ws.visible("nothing-matches").is_empty());
    // matches on method and URL too
    assert!(!ws.visible("get").is_empty());
    assert!(!ws.visible("https://x/c").is_empty());
}

#[test]
fn remove_item_removes_descendants_and_clears_active_request() {
    let mut ws = sample();
    ws.active_request = Some("r2".into());
    ws.remove_item("f1");
    let ids: Vec<&str> = ws.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, vec!["r3"]);
    assert_eq!(ws.active_request, None);
}

#[test]
fn duplicate_top_level_inserts_after_source_with_new_pair_ids() {
    let mut ws = sample();
    let new = ws.duplicate_item("r3", None).expect("copy");
    let pos = ws.items.iter().position(|i| i.id == new).unwrap();
    assert_eq!(ws.items[pos - 1].id, "r3");
    assert_eq!(ws.items[pos].name, "request r3 (Copy)");
    let (orig, copy) = (
        ws.item("r3").unwrap().req().unwrap(),
        ws.item(&new).unwrap().req().unwrap(),
    );
    assert_ne!(orig.params[0].id, copy.params[0].id);
}

#[test]
fn duplicate_folder_copies_children_under_the_new_folder() {
    let mut ws = sample();
    let new = ws.duplicate_item("f1", None).expect("copy");
    let children: Vec<&Item> = ws
        .items
        .iter()
        .filter(|i| i.parent.as_deref() == Some(new.as_str()))
        .collect();
    assert_eq!(children.len(), 2, "r1 and f2 are copied under the new folder");
    let grandchildren = ws
        .items
        .iter()
        .filter(|i| children.iter().any(|c| i.parent.as_deref() == Some(c.id.as_str())))
        .count();
    assert_eq!(grandchildren, 1, "r2 is copied under the copied f2");
}

#[test]
fn duplicate_missing_item_returns_none() {
    let mut ws = sample();
    assert!(ws.duplicate_item("nope", None).is_none());
}

#[test]
fn descendant_check_walks_up_the_tree() {
    let ws = sample();
    assert!(ws.is_descendant("r2", "f1"));
    assert!(ws.is_descendant("f1", "f1"));
    assert!(!ws.is_descendant("r3", "f1"));
    assert!(!ws.is_descendant("missing", "f1"));
}

#[test]
fn move_into_own_descendant_is_refused() {
    let mut ws = sample();
    ws.move_item("f1", Some("f2".into()), None);
    assert_eq!(ws.item("f1").unwrap().parent, None);
}

#[test]
fn move_reorders_and_reparents() {
    let mut ws = sample();
    ws.move_item("r3", Some("f2".into()), Some("r2"));
    assert_eq!(ws.item("r3").unwrap().parent.as_deref(), Some("f2"));
    let order: Vec<&str> = ws.items.iter().map(|i| i.id.as_str()).collect();
    let r3 = order.iter().position(|x| *x == "r3").unwrap();
    let r2 = order.iter().position(|x| *x == "r2").unwrap();
    assert!(r3 < r2);
    // moving an unknown item or before an unknown target is a no-op or appends
    ws.move_item("ghost", None, None);
    ws.move_item("r1", None, Some("ghost"));
    assert_eq!(ws.items.last().unwrap().id, "r1");
}

#[test]
fn env_merge_sub_wins_and_bad_json_is_ignored() {
    let base = r#"{"a":"1","b":"2"}"#;
    let v = merged_env(base, Some(r#"{"b":"3"}"#));
    assert_eq!(v["a"], "1");
    assert_eq!(v["b"], "3");
    let v = merged_env("not json", Some(r#"[1,2]"#));
    assert_eq!(v, serde_json::json!({}));
    assert_eq!(merged_env(base, None)["b"], "2");
}

#[test]
fn interpolate_handles_unterminated_and_unknown_tokens() {
    let env = merged_env(r#"{"h":"x"}"#, None);
    assert_eq!(interpolate("a {{ h", &env), "a {{ h");
    assert_eq!(interpolate("{% uuid", &env), "{% uuid");
    assert_eq!(interpolate("{% nope %}", &env), "{% nope %}");
    assert_eq!(interpolate("{{ h }}{{ h }}", &env), "xx");
    assert_eq!(interpolate("é{{ h }}ü", &env), "éxü");
}

#[test]
fn interpolate_expands_builtin_tags() {
    let env = serde_json::json!({});
    let out = interpolate("{% uuid 'v4' %}", &env);
    assert_eq!(out.len(), 36);
    assert!(interpolate("{% timestamp %}", &env).parse::<u64>().is_ok());
    assert!(interpolate("{% now 'millis' %}", &env).parse::<u64>().unwrap() > 1_000_000_000_000);
    assert!(interpolate("{% now 'unix' %}", &env).parse::<u64>().is_ok());
    assert!(interpolate("{% now 'iso-8601' %}", &env).ends_with('Z'));
}

#[test]
fn iso8601_matches_known_dates() {
    assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso8601(951782400), "2000-02-29T00:00:00.000Z");
    assert_eq!(iso8601(1767225599), "2025-12-31T23:59:59.000Z");
}

#[test]
fn the_shared_copy_of_a_collection_leaves_out_private_environments() {
    let mut ws = Workspace::new("w");
    for (id, private) in [("public", false), ("secret", true)] {
        ws.environments.push(Environment {
            id: id.into(),
            name: id.into(),
            data: "{}".into(),
            color: 0,
            private,
            parent: None,
        });
    }
    let shared = ws.shared_copy();
    assert_eq!(
        shared.environments.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        ["public"]
    );
    assert_eq!(ws.environments.len(), 2, "the local collection keeps every environment");
}

#[test]
fn request_order_is_the_item_list_order_and_survives_a_save() {
    let mut ws = Workspace::new("order");
    for id in ["a", "b", "c", "d"] {
        request(&mut ws, id, None, &format!("https://x/{id}"));
    }
    // Drag "d" above "b", then "a" to the end.
    ws.move_item("d", None, Some("b"));
    ws.move_item("a", None, None);
    let shown = |ws: &Workspace| -> Vec<String> {
        ws.visible("")
            .into_iter()
            .map(|(i, _)| ws.items[i].id.clone())
            .collect()
    };
    assert_eq!(shown(&ws), vec!["d", "b", "c", "a"]);

    let dir = std::env::temp_dir().join(format!("insomnia-rs-order-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("data.json");
    let mut data = Data::default();
    data.workspaces.push(ws);
    data.save_to(&path);
    let LoadResult::Loaded(back) = load_from(&path) else {
        panic!("the saved file loads");
    };
    assert_eq!(shown(&back.workspaces[0]), vec!["d", "b", "c", "a"]);
    crate::test_util::remove_tree(&dir);
}
