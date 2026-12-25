//! Collections: the tabs that come back with a collection, Quick Open (⌘P), and moving items to another
//! collection.

use super::request_view::click;
use super::sending_paths::new_request;
use super::*;
use crate::app::{MenuAction, Modal};
use crate::model::{Item, ItemKind, ReqProto, RequestData};
use gpui::Focusable;

fn add_folder(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str, name: &str) {
    let (id, name) = (id.to_string(), name.to_string());
    act(window, vcx, move |app, _, _| {
        app.ws_mut().expect("workspace").items.push(Item {
            id,
            parent: None,
            name,
            expanded: true,
            kind: ItemKind::Folder,
        });
    });
}

#[gpui::test]
fn the_open_tabs_come_back_when_a_collection_is_opened_again(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let first = new_request(window, &mut vcx, "First", ReqProto::Http);
    let second = new_request(window, &mut vcx, "Second", ReqProto::Http);
    let home = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    act(window, &mut vcx, |app, w, cx| app.create_workspace("Elsewhere", w, cx));
    assert!(
        act(window, &mut vcx, |app, _, _| app.tabs.is_empty()),
        "a new collection starts with no tabs"
    );
    act(window, &mut vcx, move |app, w, cx| app.open_workspace(&home, w, cx));
    let tabs = act(window, &mut vcx, |app, _, _| app.tabs.clone());
    assert_eq!(tabs, vec![first, second]);
}

#[gpui::test]
fn a_saved_tab_for_a_request_that_was_deleted_is_not_restored(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let kept = new_request(window, &mut vcx, "Kept", ReqProto::Http);
    let gone = new_request(window, &mut vcx, "Gone", ReqProto::Http);
    let home = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    act(window, &mut vcx, |app, w, cx| app.create_workspace("Elsewhere", w, cx));
    act(window, &mut vcx, {
        let home = home.clone();
        move |app, w, cx| {
            app.open_workspace(&home, w, cx);
            app.ws_mut().expect("workspace").items.retain(|i| i.id != gone);
            app.open_workspace(&home, w, cx);
        }
    });
    let tabs = act(window, &mut vcx, |app, _, _| app.tabs.clone());
    assert_eq!(tabs, vec![kept]);
}

#[gpui::test]
fn quick_open_finds_a_request_by_name_or_url_and_opens_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let alpha = new_request(window, &mut vcx, "Alpha", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.url = "https://example.test/orders".into())
    });
    new_request(window, &mut vcx, "Beta", ReqProto::Http);
    act(window, &mut vcx, |app, w, cx| app.open_quick_open(w, cx));
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::QuickOpen)
    ));
    assert!(
        act(window, &mut vcx, |app, w, cx| app
            .quick_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(w)),
        "typing goes straight into the search box"
    );
    act(window, &mut vcx, |app, w, cx| {
        app.quick_input.update(cx, |s, cx| s.set_value("ORDERS", w, cx));
    });
    frame(window, &mut vcx);
    let names = act(window, &mut vcx, |app, _, cx| {
        app.quick_open_matches(cx).into_iter().map(|m| m.1).collect::<Vec<_>>()
    });
    assert_eq!(names, vec!["Alpha".to_string()], "a URL match is found, ignoring case");
    click(window, &mut vcx, "qo-0");
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
    assert_eq!(act(window, &mut vcx, |app, _, _| app.active_id()), Some(alpha));
}

#[gpui::test]
fn quick_open_says_when_nothing_matches_and_does_nothing_without_a_collection(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, w, cx| app.open_quick_open(w, cx));
    act(window, &mut vcx, |app, w, cx| {
        app.quick_input.update(cx, |s, cx| s.set_value("zzz-none", w, cx));
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, cx| app
        .quick_open_matches(cx)
        .is_empty()));
    act(window, &mut vcx, |app, _, _| app.cur_ws = None);
    act(window, &mut vcx, |app, w, cx| app.open_quick_open(w, cx));
    assert!(!matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::QuickOpen)
    ));
}

#[gpui::test]
fn a_folder_and_its_requests_move_to_another_collection(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Seed", ReqProto::Http);
    let home = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    add_folder(window, &mut vcx, "fld_move", "Moving");
    let inside = new_request(window, &mut vcx, "Inside", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        for it in &mut w.items {
            if it.id == inside {
                it.parent = Some("fld_move".into());
            }
        }
    });
    act(window, &mut vcx, |app, w, cx| app.create_workspace("Target", w, cx));
    let target = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    act(window, &mut vcx, {
        let home = home.clone();
        move |app, w, cx| app.open_workspace(&home, w, cx)
    });
    let labels = act(window, &mut vcx, move |app, _, _| {
        app.move_menu_items("fld_move")
            .into_iter()
            .map(|m| m.label.to_string())
            .collect::<Vec<_>>()
    });
    assert!(labels.iter().any(|l| l == "Move to Target"), "{labels:?}");
    assert!(
        !labels.iter().any(|l| l.ends_with("Pipeline")),
        "not the collection it is in: {labels:?}"
    );

    act(window, &mut vcx, {
        let target = target.clone();
        move |app, w, cx| app.run_action(MenuAction::MoveToWorkspace("fld_move".into(), target), w, cx)
    });
    let (here, there) = act(window, &mut vcx, move |app, _, _| {
        let here: Vec<String> = app
            .data
            .workspaces
            .iter()
            .find(|w| w.id == home)
            .map(|w| w.items.iter().map(|i| i.id.clone()).collect())
            .unwrap_or_default();
        let there: Vec<(String, Option<String>)> = app
            .data
            .workspaces
            .iter()
            .find(|w| w.id == target)
            .map(|w| w.items.iter().map(|i| (i.id.clone(), i.parent.clone())).collect())
            .unwrap_or_default();
        (here, there)
    });
    assert!(!here.iter().any(|i| i == "fld_move" || i == &inside));
    assert!(there.iter().any(|(i, p)| i == "fld_move" && p.is_none()));
    assert!(
        there
            .iter()
            .any(|(i, p)| i == &inside && p.as_deref() == Some("fld_move"))
    );
    let _ = RequestData::default();
}

#[gpui::test]
fn moving_to_a_collection_that_is_gone_leaves_the_items_where_they_were(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let inside = new_request(window, &mut vcx, "Stays", ReqProto::Http);
    act(window, &mut vcx, {
        let inside = inside.clone();
        move |app, w, cx| app.move_item_to_workspace(&inside, "wrk_gone", w, cx)
    });
    assert!(act(window, &mut vcx, move |app, _, _| app
        .ws()
        .is_some_and(|w| w.item(&inside).is_some())));
}

#[gpui::test]
fn moving_into_the_same_collection_or_moving_nothing_changes_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let inside = new_request(window, &mut vcx, "Here", ReqProto::Http);
    let (count, here) = act(window, &mut vcx, |app, _, _| {
        let w = app.ws().expect("a collection is open");
        (w.items.len(), w.id.clone())
    });
    act(window, &mut vcx, {
        let (inside, here) = (inside.clone(), here.clone());
        move |app, w, cx| app.move_item_to_workspace(&inside, &here, w, cx)
    });
    act(window, &mut vcx, |app, w, cx| app.create_workspace("Other", w, cx));
    let other = act(window, &mut vcx, |app, _, _| {
        app.ws().map(|w| w.id.clone()).unwrap_or_default()
    });
    act(window, &mut vcx, {
        let here = here.clone();
        move |app, w, cx| app.open_workspace(&here, w, cx)
    });
    act(window, &mut vcx, move |app, w, cx| {
        app.move_item_to_workspace("no_such_item", &other, w, cx)
    });
    let after = act(window, &mut vcx, |app, _, _| app.ws().map_or(0, |w| w.items.len()));
    assert_eq!(after, count);
}

#[gpui::test]
fn enter_in_quick_open_opens_the_first_match(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let alpha = new_request(window, &mut vcx, "Alpha", ReqProto::Http);
    new_request(window, &mut vcx, "Beta", ReqProto::Http);
    act(window, &mut vcx, |app, w, cx| app.open_quick_open(w, cx));
    act(window, &mut vcx, |app, w, cx| {
        app.quick_input.update(cx, |s, cx| s.set_value("alpha", w, cx));
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, w, cx| {
        app.quick_input.update(cx, |s, cx| s.focus(w, cx));
    });
    vcx.simulate_keystrokes("enter");
    frame(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.active_id()), Some(alpha));
}

#[gpui::test]
fn quick_open_says_no_requests_match_when_the_search_finds_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Alpha", ReqProto::Http);
    act(window, &mut vcx, |app, w, cx| app.open_quick_open(w, cx));
    act(window, &mut vcx, |app, w, cx| {
        app.quick_input.update(cx, |s, cx| s.set_value("no such thing", w, cx));
    });
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("qo-0").is_none());
}

#[gpui::test]
fn copy_headers_with_no_response_puts_nothing_on_the_clipboard(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Bare", ReqProto::Http);
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::CopyResponseHeaders, w, cx);
    });
    assert!(vcx.read_from_clipboard().is_none());
}

#[gpui::test]
fn a_postman_environment_joins_the_open_collection_and_otherwise_becomes_its_own(cx: &mut TestAppContext) {
    let env = r#"{ "name": "Staging", "_postman_variable_scope": "environment",
      "values": [{ "key": "host", "value": "https://staging.example.com", "enabled": true }] }"#;
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Shop", window, cx)
    });
    let before = act(window, &mut vcx, |app, _, _| app.data.workspaces.len());

    act(window, &mut vcx, move |app, window, cx| {
        app.import_text(env, window, cx)
    });
    let (count, names) = act(window, &mut vcx, |app, _, _| {
        let w = app.ws().expect("collection stays open");
        (
            app.data.workspaces.len(),
            w.environments.iter().map(|e| e.name.clone()).collect::<Vec<_>>(),
        )
    });
    assert_eq!(count, before, "no new collection");
    assert_eq!(names, ["Staging"]);

    act(window, &mut vcx, |app, _, cx| app.go_dashboard(cx));
    act(window, &mut vcx, move |app, window, cx| {
        app.import_text(env, window, cx)
    });
    let first = act(window, &mut vcx, |app, _, _| app.data.workspaces[0].clone());
    assert_eq!(first.name, "Staging");
    assert_eq!(first.environments.len(), 1);
}

#[gpui::test]
fn the_window_takes_keys_with_nothing_clicked_so_shortcuts_work(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |_, w, cx| w.blur(cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |_, w, cx| w.focused(cx).is_some()));
}

#[gpui::test]
fn the_sidebar_builds_only_the_rows_in_view(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, w, cx| {
        app.create_workspace("Many", w, cx);
        let ws = app.ws_mut().expect("just created");
        for i in 0..2000 {
            ws.items.push(Item {
                id: format!("req_many_{i}"),
                parent: None,
                name: format!("Request {i}"),
                expanded: false,
                kind: ItemKind::Request(Box::default()),
            });
        }
        cx.notify();
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("sidebar-row-0").is_some());
    assert!(
        vcx.debug_bounds("sidebar-row-1999").is_none(),
        "rows far below the view are not built"
    );
}

#[gpui::test]
fn typing_is_saved_once_it_pauses(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Typed", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| {
        app.save_soon(cx);
        app.save_soon(cx);
    });
    assert!(act(window, &mut vcx, |app, _, _| app.save_pending));
    vcx.executor().advance_clock(std::time::Duration::from_secs(1));
    vcx.run_until_parked();
    assert!(
        !act(window, &mut vcx, |app, _, _| app.save_pending),
        "saved after the pause"
    );
    act(window, &mut vcx, |app, _, _| app.flush_save());
    assert!(!act(window, &mut vcx, |app, _, _| app.save_pending));
}

#[gpui::test]
fn typing_not_yet_saved_is_saved_when_the_app_quits(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Typed", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| app.save_soon(cx));
    assert!(act(window, &mut vcx, |app, _, _| app.save_pending));
    act(window, &mut vcx, |_, w, cx| {
        w.dispatch_action(Box::new(crate::app::Quit), cx)
    });
    vcx.run_until_parked();
    assert!(!act(window, &mut vcx, |app, _, _| app.save_pending));
}
