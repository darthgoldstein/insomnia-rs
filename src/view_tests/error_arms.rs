//! Defensive branches: actions that run with no workspace open, tag lookups that fall back to the
//! response history, and code or cURL actions for items that no longer exist.

use super::request_view::click;
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::app::{KvKind, MenuAction};
use crate::model::ReqProto;

fn no_workspace(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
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

/// A loopback server that waits `delay` before every reply, so a test can act while a send is in flight.
fn slow_serve(delay: std::time::Duration) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten().take(10) {
            // One read is enough: the request head is small, and the reply does not depend on it.
            let mut chunk = [0u8; 1024];
            let _ = stream.read(&mut chunk);
            std::thread::sleep(delay);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            );
        }
    });
    format!("http://{addr}")
}

#[gpui::test]
fn running_the_collection_with_no_workspace_does_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    no_workspace(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.runner.is_empty()));
}

#[gpui::test]
fn starting_the_runner_again_stops_the_run_that_was_already_going(cx: &mut TestAppContext) {
    let base = slow_serve(std::time::Duration::from_millis(0));
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "One", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| {
        app.run_all(window, cx);
        app.runner_running = false;
        app.run_all(window, cx);
    });
    let one_row = wait_for(window, &mut vcx, |app| app.runner.len() == 1 && !app.runner_running);
    let rows = act(window, &mut vcx, |app, _, _| app.runner.len());
    assert!(one_row, "only the newer run reports rows: {rows}");
}

#[gpui::test]
fn a_response_for_a_request_that_is_no_longer_selected_is_still_kept(cx: &mut TestAppContext) {
    let base = slow_serve(std::time::Duration::from_millis(300));
    let (window, mut vcx) = open_app(cx);
    let a = new_request(window, &mut vcx, "First", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    // Selecting another request while the first one is in flight.
    let _ = new_request(window, &mut vcx, "Second", ReqProto::Http);
    let kept = {
        let a = a.clone();
        wait_for(window, &mut vcx, move |app| app.responses.contains_key(&a))
    };
    assert!(kept, "the response was stored for the first request");
}

#[gpui::test]
fn asking_for_a_run_while_one_is_going_does_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.runner_running = true;
        app.run_all(window, cx);
    });
    assert!(act(window, &mut vcx, |app, _, _| app.runner.is_empty()
        && app.runner_gen == 0));
}

#[gpui::test]
fn a_cancelled_proto_picker_leaves_the_file_unchanged(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::GrpcPick, w, cx)
    });
    vcx.simulate_path_prompt_response(|_| None);
    frame(window, &mut vcx);
    let shown = act(window, &mut vcx, |app, _, cx| {
        app.grpc_input.read(cx).value().to_string()
    });
    assert!(shown.is_empty(), "{shown:?}");
}

#[gpui::test]
fn committing_while_in_bulk_mode_leaves_the_rows_to_the_bulk_editor(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Bulk", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| {
        app.bulk = true;
        app.commit(cx);
        app.bulk = false;
    });
    assert!(act(window, &mut vcx, |app, _, _| app.active_req().is_some()));
}

#[gpui::test]
fn a_response_that_arrives_after_the_selection_moved_is_still_kept(cx: &mut TestAppContext) {
    let base = slow_serve(std::time::Duration::from_millis(0));
    let (window, mut vcx) = open_app(cx);
    let a = new_request(window, &mut vcx, "First", ReqProto::Http);
    let b = new_request(window, &mut vcx, "Second", ReqProto::Http);
    act(window, &mut vcx, {
        let a = a.clone();
        move |app, w, cx| app.select_request_force(&a, w, cx)
    });
    frame(window, &mut vcx);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, {
        let b = b.clone();
        move |app, w, cx| {
            app.send(w, cx);
            app.select_request_force(&b, w, cx);
        }
    });
    let kept = {
        let a = a.clone();
        wait_for(window, &mut vcx, move |app| app.responses.contains_key(&a))
    };
    assert!(kept, "the first request's response is stored");
}

#[gpui::test]
fn a_run_waits_while_its_request_is_still_in_flight(cx: &mut TestAppContext) {
    let base = slow_serve(std::time::Duration::from_millis(300));
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Slow", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, w, cx| app.run_all(w, cx));
    assert!(wait_for(window, &mut vcx, |app| app.runner.len() == 1 && !app.runner_running));
    let error = act(window, &mut vcx, |app, _, _| {
        app.runner.first().and_then(|r| r.error.clone())
    });
    assert_eq!(error, None);
}
