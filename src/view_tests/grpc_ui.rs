//! gRPC in the app: services from server reflection, cancelling a call, sending a logged message again, and the
//! request's certificate settings.

use super::request_view::click;
use super::sending_paths::{new_request, set_body, set_url};
use super::*;
use crate::grpc::tests::{HANG_PROTO, PROTO, proto_file, start_echo_server, start_reflecting_server};
use crate::model::ReqProto;

fn status_of(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str) -> String {
    let id = id.to_string();
    act(window, vcx, move |app, _, _| {
        app.grpc_results.get(&id).map(|r| r.0.clone()).unwrap_or_default()
    })
}

fn add_token(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.headers.push(crate::model::Pair::new("x-token", "t")))
    });
    act(window, vcx, |app, window, cx| app.load_request(window, cx));
}

#[gpui::test]
fn a_call_can_take_its_services_from_server_reflection(cx: &mut TestAppContext) {
    let port = start_reflecting_server(PROTO, false);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Reflected", ReqProto::Grpc);
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    add_token(window, &mut vcx);
    act(window, &mut vcx, |app, _, _| app.req_tab = crate::app::ReqTab::Proto);
    frame(window, &mut vcx);
    click(window, &mut vcx, "grpc-src-reflect");
    assert!(wait_for(window, &mut vcx, |app| app.grpc_reflecting.is_none()
        && !app.grpc_methods().is_empty()));
    let (reflect, method) = act(window, &mut vcx, |app, _, _| {
        let r = app.active_req().unwrap();
        (r.grpc_reflect, r.grpc_method.clone())
    });
    assert!(reflect);
    assert_eq!(method, "/t.Echo/Say", "the first method is picked");
    assert!(vcx.debug_bounds("grpc-reflect-load").is_some());

    set_body(window, &mut vcx, r#"{"a": "from reflection"}"#);
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let id2 = id.clone();
    assert!(wait_for(window, &mut vcx, move |app| app
        .grpc_results
        .get(&id2)
        .is_some_and(|r| r.0.starts_with("Ok"))));

    // Back to proto files: none are set, so the call explains what is missing.
    click(window, &mut vcx, "grpc-src-files");
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    assert!(status_of(window, &mut vcx, &id).contains("proto file"));
}

#[gpui::test]
fn reflection_from_a_server_without_it_explains_the_failure(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "No reflection", ReqProto::Grpc);
    act(window, &mut vcx, |app, window, cx| {
        app.grpc_set_reflect(true, window, cx)
    });
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Enter the server address first")
    );
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    assert!(wait_for(window, &mut vcx, |app| app.grpc_reflecting.is_none()
        && app.grpc_note().is_some_and(|(_, bad)| bad)));
    let note = act(window, &mut vcx, |app, _, _| app.grpc_note()).unwrap().0;
    assert!(note.starts_with("Could not load the server"), "{note}");
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    assert!(status_of(window, &mut vcx, &id).contains("server's services"));
}

#[gpui::test]
fn a_running_call_is_cancelled_from_the_send_button(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Slow", ReqProto::Grpc);
    let path = proto_file("ui-hang", HANG_PROTO).to_string_lossy().into_owned();
    act(window, &mut vcx, move |app, window, cx| {
        app.grpc_input.update(cx, |s, cx| s.set_value(path, window, cx))
    });
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    // The call blocks the test's executor, so it is cancelled from another thread, as the button would.
    act(window, &mut vcx, |app, window, cx| {
        app.grpc_send(window, cx);
        let flag = app
            .grpc_cancel
            .values()
            .next()
            .expect("a cancel switch while the call runs")
            .clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        });
    });
    let id2 = id.clone();
    assert!(wait_for(window, &mut vcx, move |app| app
        .grpc_results
        .get(&id2)
        .is_some_and(|r| r.0.starts_with("Cancelled"))));
    assert!(act(window, &mut vcx, |app, _, _| app.grpc_busy.is_empty()
        && app.grpc_cancel.is_empty()));

    // While a call runs, the Send button reads Cancel and flips the call's switch.
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    act(window, &mut vcx, {
        let (id, flag) = (id.clone(), flag.clone());
        move |app, _, _| {
            app.grpc_busy.insert(id.clone());
            app.grpc_cancel.insert(id, flag);
        }
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "send");
    assert!(flag.load(std::sync::atomic::Ordering::SeqCst));
    // The message sent is offered again above the editor.
    act(window, &mut vcx, |app, _, _| app.req_tab = crate::app::ReqTab::Body);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("ws-recent-0").is_some());
}

#[gpui::test]
fn a_message_from_an_open_call_can_be_edited_and_sent_again(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Chat", ReqProto::Grpc);
    let path = proto_file("ui-chat", PROTO).to_string_lossy().into_owned();
    act(window, &mut vcx, move |app, window, cx| {
        app.grpc_input.update(cx, |s, cx| s.set_value(path, window, cx))
    });
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    let chat = act(window, &mut vcx, |app, _, _| {
        app.grpc_methods().iter().position(|m| m.label == "Echo/Chat")
    });
    act(window, &mut vcx, move |app, window, cx| {
        app.grpc_select(chat.unwrap(), window, cx)
    });
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    set_body(window, &mut vcx, r#"{"a":"first"}"#);
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let id2 = id.clone();
    let received = move |app: &mut Rustomnia, n: usize| {
        app.grpc_streams.get(&id2).is_some_and(|s| {
            s.log
                .lock()
                .unwrap()
                .iter()
                .filter(|(d, _)| matches!(d, crate::ws::Dir::In))
                .count()
                >= n
        })
    };
    let r1 = received.clone();
    assert!(wait_for(window, &mut vcx, move |app| r1(app, 1)));
    frame(window, &mut vcx);

    // The sent message is the log's second row (after "Connecting…").
    let out_row = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| {
            app.grpc_streams[&id]
                .log
                .lock()
                .unwrap()
                .iter()
                .position(|(d, _)| matches!(d, crate::ws::Dir::Out))
                .unwrap()
        }
    });
    set_body(window, &mut vcx, "changed");
    click(window, &mut vcx, String::leak(format!("grpc-edit-{out_row}")));
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert!(
        body.contains("first"),
        "Edit puts the message back in the editor: {body}"
    );

    click(window, &mut vcx, String::leak(format!("grpc-resend-{out_row}")));
    let r2 = received.clone();
    let ok = wait_for(window, &mut vcx, move |app| r2(app, 2));
    let log = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.grpc_streams.get(&id).map(|s| s.log.lock().unwrap().clone())
    });
    assert!(ok, "the message went into the open call again: {log:?}");

    // Cancel closes the open call at once.
    click(window, &mut vcx, "grpc-cancel");
    assert!(wait_for(window, &mut vcx, move |app| !app.grpc_stream_live(&id)));
}

#[gpui::test]
fn a_grpc_request_shows_the_certificate_switch_in_its_settings(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Secure rpc", ReqProto::Grpc);
    act(window, &mut vcx, move |app, window, cx| {
        app.run_action(crate::app::MenuAction::ItemSettings(id), window, cx)
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("rq-verify").is_some());
    click(window, &mut vcx, "rq-verify");
    assert!(act(window, &mut vcx, |app, _, _| app
        .active_req()
        .is_some_and(|r| !r.verify_tls)));
}

#[gpui::test]
fn the_end_stream_button_closes_the_sending_side(cx: &mut TestAppContext) {
    let port = start_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Ending", ReqProto::Grpc);
    let path = proto_file("ui-end", PROTO).to_string_lossy().into_owned();
    act(window, &mut vcx, move |app, window, cx| {
        app.grpc_input.update(cx, |s, cx| s.set_value(path, window, cx))
    });
    act(window, &mut vcx, |app, window, cx| app.grpc_load(window, cx));
    let chat = act(window, &mut vcx, |app, _, _| {
        app.grpc_methods().iter().position(|m| m.label == "Echo/Chat")
    });
    act(window, &mut vcx, move |app, window, cx| {
        app.grpc_select(chat.unwrap(), window, cx)
    });
    set_url(window, &mut vcx, &format!("127.0.0.1:{port}"));
    set_body(window, &mut vcx, r#"{"a":"bye"}"#);
    act(window, &mut vcx, |app, window, cx| app.grpc_send(window, cx));
    let id2 = id.clone();
    assert!(wait_for(window, &mut vcx, move |app| app.grpc_stream_live(&id2)));
    act(window, &mut vcx, |app, _, _| app.req_tab = crate::app::ReqTab::Body);
    frame(window, &mut vcx);
    click(window, &mut vcx, "grpc-end");
    assert!(wait_for(window, &mut vcx, move |app| !app.grpc_stream_live(&id)));
}

#[gpui::test]
fn ping_and_recall_without_a_connection_or_history_change_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Idle", ReqProto::Ws);
    act(window, &mut vcx, |app, _, cx| app.ws_ping(cx));
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Not connected")
    );
    set_body(window, &mut vcx, "kept");
    act(window, &mut vcx, |app, window, cx| app.ws_recall(3, window, cx));
    assert_eq!(
        act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string()),
        "kept"
    );
    // Choosing a method before any proto is loaded does nothing.
    act(window, &mut vcx, |app, window, cx| app.grpc_select(0, window, cx));
}
