//! Defensive branches: actions that run with no workspace open, tag lookups that fall back to the
//! response history, and code or cURL actions for items that no longer exist.

use super::request_view::click;
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::app::{KvKind, MenuAction};
use crate::model::ReqProto;

fn no_workspace(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) {
    let _ = new_request(window, vcx, "Anchor", ReqProto::Http);
    act(window, vcx, |app, _, _| app.cur_ws = None);
}

#[gpui::test]
fn mock_and_certificate_actions_with_no_workspace_change_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    no_workspace(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[0].update(cx, |s, cx| s.set_value("get".to_string(), window, cx));
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("status".to_string(), window, cx));
        app.run_action(MenuAction::AddMockRoute, window, cx);
        app.run_action(MenuAction::DeleteMockRoute("m".into()), window, cx);
        app.run_action(MenuAction::DeleteCert("c".into()), window, cx);
        app.run_action(MenuAction::ToggleCert("c".into()), window, cx);
        app.save_ca(cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_none()));
}

#[gpui::test]
fn a_mock_path_without_a_leading_slash_gets_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[0].update(cx, |s, cx| s.set_value("get".to_string(), window, cx));
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("users".to_string(), window, cx));
        app.run_action(MenuAction::AddMockRoute, window, cx);
    });
    let paths: Vec<String> = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .map(|w| w.mock_routes.iter().map(|r| r.path.clone()).collect())
            .unwrap_or_default()
    });
    assert!(paths.iter().any(|p| p == "/users"), "{paths:?}");
}

#[gpui::test]
fn code_and_curl_actions_for_missing_items_do_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.render_code(window, cx);
        app.modal = Some(Modal::Code("gone".into()));
        app.render_code(window, cx);
        app.copy_curl("gone", cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.toast.is_none()));
}

#[gpui::test]
fn a_response_tag_falls_back_to_the_history_when_the_latest_response_is_gone(cx: &mut TestAppContext) {
    let first = serve(vec![ok_reply(r#"{"tok": "abc"}"#)]);
    let second = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let a = new_request(window, &mut vcx, "First", ReqProto::Http);
    set_url(window, &mut vcx, &first);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &a).expect("first response");
    {
        let a = a.clone();
        act(window, &mut vcx, move |app, _, _| {
            app.responses.remove(&a);
        });
    }

    let b = new_request(window, &mut vcx, "Second", ReqProto::Http);
    set_url(window, &mut vcx, &second);
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx)
    });
    let tag = format!("{{% response 'body', '{a}', '$.tok' %}}");
    act(window, &mut vcx, move |app, window, cx| {
        let row = app.headers.last().expect("row added").clone();
        row.name
            .update(cx, |s, cx| s.set_value("X-Tok".to_string(), window, cx));
        row.value.update(cx, |s, cx| s.set_value(tag, window, cx));
    });
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &b).expect("second response");
    assert!(
        res.timeline.iter().any(|(_, m)| m.contains("X-Tok: abc")),
        "the header tag resolved from the history: {:?}",
        res.timeline
    );
}
