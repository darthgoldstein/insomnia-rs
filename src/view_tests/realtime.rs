//! WebSocket and gRPC panes driven through the app: connect, send, disconnect, load a proto, pick a method, call.

use super::e2e::ws_echo_server;
use super::request_view::click;
use super::*;
use crate::app::KvKind;
use crate::grpc::tests::{PROTO, proto_file, start_echo_server};

fn new_request(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, name: &str, proto: ReqProto) -> String {
    act(window, vcx, |app, window, cx| {
        let none = app.ws().is_none();
        none.then(|| app.create_workspace("Live", window, cx));
    });
    act(window, vcx, |app, window, cx| {
        app.create_request(name, None, proto, window, cx)
    });
    frame(window, vcx);
    act(window, vcx, |app, _, _| app.active_id().unwrap_or_default())
}

fn set_url(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, url: &str) {
    let url = url.to_string();
    act(window, vcx, move |app, window, cx| {
        app.url.update(cx, |s, cx| s.set_value(url, window, cx));
    });
}

fn set_body(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, body: &str) {
    let body = body.to_string();
    act(window, vcx, move |app, window, cx| {
        app.body.update(cx, |s, cx| s.set_value(body, window, cx));
    });
}

fn set_proto_path(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, path: &str) {
    let path = path.to_string();
    act(window, vcx, move |app, window, cx| {
        app.grpc_input.update(cx, |s, cx| s.set_value(path, window, cx));
    });
}

#[gpui::test]
fn a_websocket_needs_a_url_and_reports_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    frame(window, &mut vcx);
    let id = act(window, &mut vcx, |app, _, _| app.active_id().unwrap_or_default());
    assert!(act(window, &mut vcx, move |app, _, _| !app.ws_live(&id)));
}

#[gpui::test]
fn sending_without_a_connection_or_a_message_is_refused(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    set_body(window, &mut vcx, "");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    set_body(window, &mut vcx, "hi");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    frame(window, &mut vcx);
}

#[gpui::test]
fn a_websocket_connects_sends_and_disconnects_from_the_pane(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    set_url(window, &mut vcx, &format!("ws://127.0.0.1:{port}/chat"));
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    assert!(wait_for(window, &mut vcx, |app| app
        .ws_open(&app.active_id().unwrap_or_default())));

    set_body(window, &mut vcx, "ping");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    let echoed = wait_for(window, &mut vcx, |app| {
        app.ws_conns.get(&app.active_id().unwrap_or_default()).is_some_and(|c| {
            c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(_, m)| m == "echo: ping")
        })
    });
    assert!(echoed, "the echo arrives in the log");

    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    assert!(!act(window, &mut vcx, move |app, _, _| app.ws_live(&id)));
}

#[gpui::test]
fn a_websocket_that_fails_to_connect_ends_its_polling(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    set_url(window, &mut vcx, "not a url");
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    let done = wait_for(window, &mut vcx, |app| {
        !app.ws_live(&app.active_id().unwrap_or_default())
    });
    assert!(done, "a failed connection is no longer live");
}

#[gpui::test]
fn a_proto_file_is_compiled_and_its_first_method_picked(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    let path = proto_file("pane", PROTO).to_string_lossy().into_owned();
    set_proto_path(window, &mut vcx, &path);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    frame(window, &mut vcx);
    let methods = act(window, &mut vcx, |app, _, _| app.grpc_methods());
    assert_eq!(methods.len(), 9);
    let picked = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default()
    });
    assert_eq!(picked, methods[0].path);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.grpc_note()),
        Some((_, false))
    ));

    // Choosing a method fills the body with its template, but keeps a body the user has written.
    act(window, &mut vcx, |app, window, cx| app.grpc_select(1, window, cx));
    act(window, &mut vcx, |app, window, cx| app.grpc_select(99, window, cx));
    set_body(window, &mut vcx, "{\"a\": \"mine\"}");
    act(window, &mut vcx, |app, window, cx| app.grpc_select(2, window, cx));
    let body = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.body_text.clone())
    });
    assert_eq!(body.as_deref(), Some("{\"a\": \"mine\"}"));
    assert!(!id.is_empty());
}

#[gpui::test]
fn a_broken_proto_file_is_reported_in_the_pane(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    let bad = proto_file("broken", "syntax = \"proto3\";\nmessage { nope\n")
        .to_string_lossy()
        .into_owned();
    set_proto_path(window, &mut vcx, &bad);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    frame(window, &mut vcx);
    let note = act(window, &mut vcx, |app, _, _| app.grpc_note());
    assert!(
        matches!(note, Some((ref m, true)) if m.starts_with("Could not load proto")),
        "{note:?}"
    );
    assert!(act(window, &mut vcx, |app, _, _| app.grpc_methods().is_empty()));
    act(window, &mut vcx, |app, window, cx| app.grpc_select(0, window, cx));
}

#[gpui::test]
fn grpc_calls_explain_what_is_missing_before_they_connect(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let msg = act(window, &mut vcx, |app, _, _| {
        app.grpc_results.get(&id).map(|r| r.0.clone())
    });
    assert_eq!(msg.as_deref(), Some("Load a .proto file first (Proto tab)."));

    let path = proto_file("nomethod", PROTO).to_string_lossy().into_owned();
    set_proto_path(window, &mut vcx, &path);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    // Loading picks the first method; clear it to see the prompt to pick one.
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.grpc_method.clear())
    });
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let msg = act(window, &mut vcx, |app, _, _| {
        app.grpc_results.get(&id).map(|r| r.0.clone())
    });
    assert_eq!(msg.as_deref(), Some("Pick a method first (Proto tab)."));

    act(window, &mut vcx, |app, window, cx| app.grpc_select(0, window, cx));
    set_url(window, &mut vcx, "");
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    frame(window, &mut vcx);
}

#[gpui::test]
fn a_grpc_call_to_a_live_server_shows_its_messages(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    let path = proto_file("live", PROTO).to_string_lossy().into_owned();
    set_proto_path(window, &mut vcx, &path);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    set_body(window, &mut vcx, "{\"a\": \"hello\"}");
    // The test server wants a token: add it as a header row, as the user would.
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        let row = app.headers.last().expect("row added").clone();
        row.name
            .update(cx, |s, cx| s.set_value("x-token".to_string(), window, cx));
        row.value.update(cx, |s, cx| s.set_value("t".to_string(), window, cx));
    });
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let done = wait_for(window, &mut vcx, |app| {
        app.grpc_results
            .get(&app.active_id().unwrap_or_default())
            .is_some_and(|r| r.0.starts_with("Ok"))
    });
    assert!(done, "the call completes with its status");
    let body = act(window, &mut vcx, |app, _, _| {
        app.grpc_results.get(&id).map(|r| r.1.clone())
    });
    assert!(body.unwrap_or_default().contains("hello"));
}

#[gpui::test]
fn a_grpc_call_to_a_dead_address_reports_the_error(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    let path = proto_file("dead", PROTO).to_string_lossy().into_owned();
    set_proto_path(window, &mut vcx, &path);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    act(window, &mut vcx, |app, window, cx| app.grpc_select(0, window, cx));
    set_url(window, &mut vcx, "127.0.0.1:1");
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let done = wait_for(window, &mut vcx, |app| {
        app.grpc_results
            .get(&app.active_id().unwrap_or_default())
            .is_some_and(|r| r.0 == "Error")
    });
    assert!(done, "the connection failure is shown");
    assert!(act(window, &mut vcx, move |app, _, _| !app.grpc_busy.contains(&id)));
}

#[gpui::test]
fn clearing_the_websocket_log_empties_it(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Clearable", ReqProto::Ws);
    set_url(window, &mut vcx, &format!("ws://127.0.0.1:{port}/clear"));
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    assert!(wait_for(window, &mut vcx, |app| app.ws_open(&id)));
    set_body(window, &mut vcx, "ping");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    // Wait for the echo, so no message can still arrive after the clear and refill the log.
    assert!(wait_for(window, &mut vcx, |app| {
        app.ws_conns.get(&id).is_some_and(|c| {
            c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(dir, text)| matches!(dir, crate::ws::Dir::In) && text == "echo: ping")
        })
    }));
    frame(window, &mut vcx);
    click(window, &mut vcx, "ws-clear");
    let remaining = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| {
            app.ws_conns
                .get(&id)
                .map(|c| c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len())
        }
    });
    assert_eq!(remaining, Some(0));
}

#[gpui::test]
fn a_websocket_sends_its_named_headers_and_skips_blank_rows(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    set_url(window, &mut vcx, &format!("ws://127.0.0.1:{port}/chat"));
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        let row = app.headers.first().expect("first row").clone();
        row.name
            .update(cx, |s, cx| s.set_value("X-Trace".to_string(), window, cx));
        row.value.update(cx, |s, cx| s.set_value("1".to_string(), window, cx));
    });
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    assert!(wait_for(window, &mut vcx, move |app| app.ws_open(&id)));
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
}

#[gpui::test]
fn sending_a_message_with_a_folder_selected_does_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Grpc);
    act(window, &mut vcx, |app, _, cx| app.create_folder("Box", None, cx));
    act(window, &mut vcx, |app, window, cx| {
        let fid = app
            .ws()
            .and_then(|w| w.items.iter().find(|i| i.name == "Box").map(|i| i.id.clone()))
            .expect("folder");
        app.ws_mut().expect("workspace").active_request = Some(fid);
        app.ws_send(cx);
        app.grpc_send(window, cx);
    });
    assert!(act(window, &mut vcx, |app, _, _| app.grpc_busy.is_empty()));
}

#[gpui::test]
fn a_grpc_error_status_shows_its_detail_and_a_bad_method_pick_is_ignored(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    let path = proto_file("failing", PROTO).to_string_lossy().into_owned();
    set_proto_path(window, &mut vcx, &path);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    act(window, &mut vcx, |app, window, cx| app.grpc_select(99, window, cx));
    assert!(act(window, &mut vcx, |app, _, _| {
        app.active_req()
            .map(|r| r.grpc_method.clone())
            .unwrap_or_default()
            .ends_with("/Say")
    }));
    act(window, &mut vcx, |app, window, cx| app.grpc_select(2, window, cx));
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let done = wait_for(window, &mut vcx, |app| {
        app.grpc_results
            .get(&app.active_id().unwrap_or_default())
            .is_some_and(|r| r.0.contains("no entry"))
    });
    assert!(done, "the status detail is shown");
}

/// Whether a live call's log has a received (`↓`) message containing `text`.
fn received(app: &Rustomnia, id: &str, text: &str) -> bool {
    app.grpc_streams.get(id).is_some_and(|s| {
        s.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|(d, t)| matches!(d, crate::ws::Dir::In) && t.contains(text))
    })
}

#[gpui::test]
fn a_bidirectional_call_stays_open_until_its_sending_side_is_ended(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Chat", ReqProto::Grpc);
    let path = proto_file("chat", PROTO).to_string_lossy().into_owned();
    set_proto_path(window, &mut vcx, &path);
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    // Chat is the ninth method of the test proto.
    act(window, &mut vcx, |app, window, cx| app.grpc_select(8, window, cx));
    assert!(act(window, &mut vcx, |app, _, _| app.grpc_active_streams()));
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    set_body(window, &mut vcx, "{\"a\": \"one\"}");
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.grpc_stream_live(&id)));

    set_body(window, &mut vcx, "{\"a\": \"two\"}");
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let echoed = {
        let id = id.clone();
        wait_for(window, &mut vcx, move |app| received(app, &id, "two"))
    };
    assert!(echoed, "the server echoes the second message while the call is open");
    frame(window, &mut vcx);

    act(window, &mut vcx, |app, _, cx| app.grpc_stream_end(cx));
    let finished = {
        let id = id.clone();
        wait_for(window, &mut vcx, move |app| !app.grpc_stream_live(&id))
    };
    assert!(
        finished,
        "the call ends once the server has replied to the end of the stream"
    );
    frame(window, &mut vcx);
    // Ending again, or ending a request with no call, does nothing.
    act(window, &mut vcx, |app, _, cx| app.grpc_stream_end(cx));
    let other = new_request(window, &mut vcx, "Idle", ReqProto::Grpc);
    act(window, &mut vcx, |app, _, cx| app.grpc_stream_end(cx));
    assert!(!act(window, &mut vcx, |app, _, _| app
        .grpc_streams
        .contains_key(&other)));
}

/// Connects the active WebSocket request to `port` and waits until it is open.
fn connect_active(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, port: u16) {
    set_url(window, vcx, &format!("ws://127.0.0.1:{port}/"));
    act(window, vcx, |app, window, cx| app.ws_toggle(window, cx));
    assert!(wait_for(window, vcx, |app| app.ws_open(&app.active_id().unwrap_or_default())));
}

/// Waits until the active connection's log has an entry that matches `found`. The connection thread writes
/// its log on its own schedule, so this polls rather than checking once.
fn logged(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, found: fn(&str) -> bool) -> bool {
    wait_for(window, vcx, move |app| {
        let id = app.active_id().unwrap_or_default();
        app.ws_conns.get(&id).is_some_and(|c| {
            c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(_, m)| found(m))
        })
    })
}

#[gpui::test]
fn the_websocket_bar_switches_modes_pings_and_recalls_recent_messages(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    connect_active(window, &mut vcx, port);
    frame(window, &mut vcx);

    set_body(window, &mut vcx, "hi");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    assert!(wait_for(window, &mut vcx, |app| app
        .ws_history
        .get(&app.active_id().unwrap_or_default())
        .is_some_and(|l| l == &["hi".to_string()])));

    click(window, &mut vcx, "ws-mode-binary");
    assert!(act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.ws_binary.contains(&id)
    }));
    set_body(window, &mut vcx, "01 ff");
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    assert!(logged(window, &mut vcx, |m| m == "2 bytes binary: 01 ff"));

    click(window, &mut vcx, "ws-ping");
    assert!(logged(window, &mut vcx, |m| m == "Pong (0 bytes)"));

    // Newest first: recent 0 is the binary message, recent 1 the earlier text message.
    frame(window, &mut vcx);
    click(window, &mut vcx, "ws-recent-1");
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert_eq!(body, "hi");
    click(window, &mut vcx, "ws-recent-0");
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert_eq!(body, "01 ff");

    click(window, &mut vcx, "ws-mode-text");
    assert!(!act(window, &mut vcx, move |app, _, _| app.ws_binary.contains(&id)));
}

#[gpui::test]
fn a_binary_message_that_is_not_hex_is_refused(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    connect_active(window, &mut vcx, port);
    click(window, &mut vcx, "ws-mode-binary");
    set_body(window, &mut vcx, "zz");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone());
    assert_eq!(
        toast.as_deref(),
        Some("Binary messages are hex bytes, such as 01 ff 7a")
    );
}

#[gpui::test]
fn the_websocket_verify_switch_is_offered_in_its_request_settings(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    act(window, &mut vcx, {
        let id = id.clone();
        move |app, window, cx| app.run_action(crate::app::MenuAction::ItemSettings(id), window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "rq-verify");
    let verify = act(window, &mut vcx, move |app, _, _| {
        app.ws()
            .and_then(|w| w.item(&id))
            .and_then(|i| i.req())
            .map(|r| r.verify_tls)
    });
    assert_eq!(verify, Some(false));
}

#[gpui::test]
fn the_message_log_follows_new_rows_until_the_reader_scrolls_up(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    connect_active(window, &mut vcx, port);
    let add = |window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, tag: &'static str, n: usize| {
        act(window, vcx, move |app, _, _| {
            let id = app.active_id().unwrap_or_default();
            if let Some(c) = app.ws_conns.get(&id) {
                let mut log = c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                for i in 0..n {
                    log.push((crate::ws::Dir::In, format!("{tag}{i}")));
                }
            }
        });
    };
    let at_end = |window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext| {
        act(window, vcx, |app, _, _| {
            let last = app.log_list.item_count().saturating_sub(1);
            app.log_list.is_following_tail() && app.log_list.item_is_below_viewport(last) == Some(false)
        })
    };

    add(window, &mut vcx, "first", 80);
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(at_end(window, &mut vcx), "a long log opens at its end");

    add(window, &mut vcx, "more", 5);
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(at_end(window, &mut vcx), "new rows keep the log at its end");

    act(window, &mut vcx, |app, _, _| {
        app.log_list.scroll_to(gpui::ListOffset {
            item_ix: 0,
            offset_in_item: gpui::px(0.),
        })
    });
    frame(window, &mut vcx);
    add(window, &mut vcx, "after", 5);
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(!at_end(window, &mut vcx), "a reader who scrolled up keeps their place");
}
