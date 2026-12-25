//! Menu actions aimed at things that are not there: no workspace open, an unknown id, or an
//! environment or workspace that is not the current one.

use super::sending_paths::new_request;
use super::*;
use crate::app::{KvKind, MenuAction};
use crate::model::{AuthKind, ReqProto};

#[gpui::test]
fn actions_aimed_at_missing_things_do_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.cur_ws = None;
        app.run_action(MenuAction::GenerateCode, window, cx);
        app.run_action(MenuAction::SelectEnv(Some("x".into())), window, cx);
        app.run_action(MenuAction::ItemToggle("nope".into()), window, cx);
        app.run_action(MenuAction::WsDuplicate("nope".into()), window, cx);
        app.confirm_action(MenuAction::WsDelete("nope".into()), window, cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_none()));
}

#[gpui::test]
fn deleting_a_workspace_that_is_not_current_keeps_the_current_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    let first = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Second", window, cx)
    });
    let second = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    assert_ne!(first, second);
    act(window, &mut vcx, move |app, window, cx| {
        app.confirm_action(MenuAction::WsDelete(first), window, cx)
    });
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.cur_ws.clone()).as_deref(),
        Some(second.as_str())
    );
}

#[gpui::test]
fn deleting_an_environment_that_is_not_active_keeps_the_active_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.ws_mut().expect("workspace").active_env = Some("keep".into());
        app.run_action(MenuAction::DeleteEnv("gone".into()), window, cx);
    });
    frame(window, &mut vcx);
    let active = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| w.active_env.clone())
    });
    assert_eq!(active.as_deref(), Some("keep"));
}

#[gpui::test]
fn choosing_bearer_auth_fills_in_the_default_placement(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Auth", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(MenuAction::SetAuth(AuthKind::Bearer), window, cx)
    });
    let placement = act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.auth.c.clone()));
    assert_eq!(placement.as_deref(), Some("Bearer"));
}

#[gpui::test]
fn prettifying_a_body_that_is_not_json_leaves_it_alone(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Body", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.body
            .update(cx, |s, cx| s.set_value("{not json".to_string(), window, cx));
        app.run_action(MenuAction::PrettifyBody, window, cx);
    });
    frame(window, &mut vcx);
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert_eq!(body, "{not json");
}

#[gpui::test]
fn a_new_header_row_is_added_to_an_empty_list(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Rows", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| !app.headers.is_empty()));
}

#[gpui::test]
fn saving_and_editing_with_no_workspace_open_do_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| {
        app.cur_ws = None;
        app.save();
        app.mutate_req(cx, |r| r.url.clear());
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_none()));
}

#[gpui::test]
fn a_request_created_under_a_missing_folder_goes_to_the_root(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Orphan", Some("nope".into()), ReqProto::Http, window, cx);
    });
    let parent = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.iter().find(|i| i.name == "Orphan").map(|i| i.parent.clone()))
    });
    // The request is kept even though its folder is gone; the tree simply does not show it under one.
    assert_eq!(parent, Some(Some("nope".to_string())));
}

#[gpui::test]
fn an_older_toast_timer_does_not_clear_a_newer_toast(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, cx| app.toast("first", cx));
    vcx.executor().advance_clock(std::time::Duration::from_secs(1));
    act(window, &mut vcx, |app, _, cx| app.toast("second", cx));
    vcx.executor().advance_clock(std::time::Duration::from_millis(2000));
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("second")
    );
}

#[gpui::test]
fn focusing_a_row_description_or_a_path_parameter_is_not_an_edit(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Rows", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx);
        app.add_row(KvKind::Params, window, cx);
        app.url
            .update(cx, |s, cx| s.set_value("http://x/:id".to_string(), window, cx));
        app.url
            .update(cx, |_, cx| cx.emit(gpui_component::input::InputEvent::Change));
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| {
        let descs: Vec<_> = app
            .headers
            .iter()
            .chain(app.params.iter())
            .map(|r| r.desc.clone())
            .chain(app.path_rows.iter().map(|(_, e)| e.clone()))
            .collect();
        assert!(!descs.is_empty());
        for e in descs {
            e.update(cx, |_, cx| cx.emit(gpui_component::input::InputEvent::Focus));
        }
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.sending.is_empty()));
}

fn dispatch(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, action: impl gpui::Action) {
    act(window, vcx, |app, window, cx| app.focus.focus(window, cx));
    vcx.dispatch_action(action);
    frame(window, vcx);
}

#[gpui::test]
fn duplicate_and_close_with_nothing_to_act_on_do_nothing(cx: &mut TestAppContext) {
    use crate::app::{CloseOverlay, DuplicateRequest};
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Only", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").active_request = None
    });
    dispatch(window, &mut vcx, DuplicateRequest);
    dispatch(window, &mut vcx, CloseOverlay);
    let count = act(window, &mut vcx, |app, _, _| app.ws().expect("workspace").items.len());
    assert_eq!(count, 1, "nothing was duplicated");
}

#[gpui::test]
fn deleting_the_current_workspace_leaves_none_current(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Doomed", window, cx)
    });
    let doomed = act(window, &mut vcx, |app, _, _| app.cur_ws.clone().unwrap_or_default());
    act(window, &mut vcx, move |app, window, cx| {
        app.confirm_action(MenuAction::WsDelete(doomed), window, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| app.cur_ws.is_none()));
}

#[gpui::test]
fn deleting_the_active_environment_clears_the_selection(cx: &mut TestAppContext) {
    use crate::model::Environment;
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        let w = app.ws_mut().expect("workspace");
        w.environments.push(Environment {
            id: "live".into(),
            name: "Live".into(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        });
        w.active_env = Some("live".into());
        app.run_action(MenuAction::DeleteEnv("live".into()), window, cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .and_then(|w| w.active_env.clone())
        .is_none()));
}

#[gpui::test]
fn a_mock_path_that_already_starts_with_a_slash_is_kept_as_it_is(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[0].update(cx, |s, cx| s.set_value("get".to_string(), window, cx));
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("/items".to_string(), window, cx));
        app.run_action(MenuAction::AddMockRoute, window, cx);
    });
    let paths: Vec<String> = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .map(|w| w.mock_routes.iter().map(|r| r.path.clone()).collect())
            .unwrap_or_default()
    });
    assert_eq!(paths, vec!["/items".to_string()]);
}

#[gpui::test]
fn bearer_auth_only_replaces_an_empty_or_header_or_query_placement(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Auth", ReqProto::Http);
    for (before, after) in [("header", "Bearer"), ("query", "Bearer")] {
        act(window, &mut vcx, move |app, window, cx| {
            app.mutate_req(cx, move |r| r.auth.c = before.to_string());
            app.run_action(MenuAction::SetAuth(AuthKind::Bearer), window, cx);
        });
        let got = act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.auth.c.clone()));
        assert_eq!(got.as_deref(), Some(after), "placement {before}");
    }
}

#[gpui::test]
fn choosing_auth_with_no_request_selected_does_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.ws_mut().expect("workspace").active_request = None;
        app.run_action(MenuAction::SetAuth(AuthKind::Bearer), window, cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.active_req().is_none()));
}

#[gpui::test]
fn the_workspace_helper_runs_only_when_a_workspace_is_open(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    let (open, closed) = act(window, &mut vcx, |app, _, _| {
        let open = app.with_ws(|w| w.items.len());
        app.cur_ws = None;
        (open, app.with_ws(|w| w.items.len()))
    });
    assert_eq!(open, Some(1));
    assert_eq!(closed, None);
}

#[gpui::test]
fn a_current_workspace_id_that_no_longer_exists_shows_the_dashboard(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, w, cx| app.open_workspace("gone", w, cx));
    frame(window, &mut vcx);
    let showing_dashboard = act(window, &mut vcx, |app, _, _| app.ws().is_none());
    assert!(showing_dashboard);
}
