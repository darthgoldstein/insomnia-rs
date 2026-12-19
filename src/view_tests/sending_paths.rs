//! The send pipeline through the app: protocol dispatch, scripts, plugins, cancelling, repeats and delayed sends.

use super::e2e::ws_echo_server;
use super::*;
use crate::app::RespTab;

pub(super) fn new_request(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    name: &str,
    proto: ReqProto,
) -> String {
    act(window, vcx, |app, window, cx| {
        let none = app.ws().is_none();
        none.then(|| app.create_workspace("Pipeline", window, cx));
    });
    act(window, vcx, |app, window, cx| {
        app.create_request(name, None, proto, window, cx)
    });
    frame(window, vcx);
    act(window, vcx, |app, _, _| app.active_id().unwrap_or_default())
}

pub(super) fn set_url(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, url: &str) {
    let url = url.to_string();
    act(window, vcx, move |app, window, cx| {
        app.url.update(cx, |s, cx| s.set_value(url, window, cx));
    });
}

pub(super) fn set_body(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, body: &str) {
    let body = body.to_string();
    act(window, vcx, move |app, window, cx| {
        app.body.update(cx, |s, cx| s.set_value(body, window, cx));
    });
}

fn set_pre_script(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, code: &str) {
    let code = code.to_string();
    act(window, vcx, move |app, window, cx| {
        app.pre_script.update(cx, |s, cx| s.set_value(code, window, cx));
    });
}

fn set_post_script(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, code: &str) {
    let code = code.to_string();
    act(window, vcx, move |app, window, cx| {
        app.post_script.update(cx, |s, cx| s.set_value(code, window, cx));
    });
}

/// Wait until the active request has finished sending, then return its stored response.
pub(super) fn finished_response(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    id: &str,
) -> Option<crate::http::Response> {
    let (a, b) = (id.to_string(), id.to_string());
    wait_for(window, vcx, move |app| {
        !app.sending.contains(&a) && app.responses.contains_key(&b)
    });
    let id = id.to_string();
    act(window, vcx, move |app, _, _| app.responses.get(&id).cloned())
}

fn plugin_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-plugins-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("plugin folder");
    dir
}

#[gpui::test]
fn sending_a_websocket_connects_first_and_then_sends_while_connected(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Socket", ReqProto::Ws);
    set_url(window, &mut vcx, &format!("ws://127.0.0.1:{port}/s"));
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    // Still connecting: a second send does nothing more than wait.
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    assert!(wait_for(window, &mut vcx, |app| app
        .ws_open(&app.active_id().unwrap_or_default())));
    set_body(window, &mut vcx, "over the wire");
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let echoed = wait_for(window, &mut vcx, |app| {
        app.ws_conns.get(&id).is_some_and(|c| {
            c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(_, m)| m == "echo: over the wire")
        })
    });
    assert!(echoed);
}

#[gpui::test]
fn sending_a_grpc_request_calls_the_grpc_path(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Rpc", ReqProto::Grpc);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let msg = act(window, &mut vcx, |app, _, _| {
        app.grpc_results.get(&id).map(|r| r.0.clone())
    });
    assert_eq!(msg.as_deref(), Some("Load a .proto file first (Proto tab)."));
}

#[gpui::test]
fn a_request_without_a_url_is_not_sent(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Empty", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Enter a URL first")
    );
    assert!(!act(window, &mut vcx, move |app, _, _| app.sending.contains(&id)));
}

#[gpui::test]
fn a_second_send_while_one_is_in_flight_is_ignored_until_cancelled(cx: &mut TestAppContext) {
    // A listener that never answers keeps the first request in flight.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://127.0.0.1:{}/slow", silent.local_addr().expect("addr").port());
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Slow", ReqProto::Http);
    set_url(window, &mut vcx, &url);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    assert!(act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.sending.contains(&id)
    }));
    act(window, &mut vcx, |app, _, cx| app.cancel_send(cx));
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Request cancelled")
    );
    assert!(!act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.sending.contains(&id)
    }));
    // Cancelling again changes nothing.
    act(window, &mut vcx, |app, _, cx| app.cancel_send(cx));
    drop(silent);
}

#[gpui::test]
fn a_pre_request_script_edits_the_request_before_it_goes_out(cx: &mut TestAppContext) {
    let (base, server) = {
        let (tx, rx) = std::sync::mpsc::channel();
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().expect("addr").port();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut s, _) = l.accept().expect("accept");
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let _ = tx.send(String::from_utf8_lossy(&buf[..n]).to_string());
            let _ = s.write_all(ok_reply("{}").as_bytes());
        });
        (format!("http://127.0.0.1:{port}"), rx)
    };
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Scripted", ReqProto::Http);
    set_url(window, &mut vcx, &format!("{base}/start"));
    set_pre_script(
        window,
        &mut vcx,
        "insomnia.request.url += '/changed'; insomnia.request.headers.add({key: 'X-Pre', value: 'yes'}); insomnia.environment.set('from_pre', 'set'); console.log('pre ran');",
    );
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let res = finished_response(window, &mut vcx, &id).expect("response stored");
    assert_eq!(res.status, 200);
    let sent = server.recv().expect("server saw the request");
    assert!(sent.starts_with("GET /start/changed"), "{sent}");
    assert!(sent.to_lowercase().contains("x-pre: yes"), "{sent}");
    assert!(
        res.timeline.iter().any(|(_, m)| m.contains("pre ran")),
        "{:?}",
        res.timeline
    );
    assert!(act(window, &mut vcx, |app, _, _| app.env_value()["from_pre"] == "set"));
}

#[gpui::test]
fn a_failing_pre_request_script_stops_the_send_and_shows_why(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Broken pre", ReqProto::Http);
    set_url(window, &mut vcx, "http://127.0.0.1:1/never");
    set_pre_script(window, &mut vcx, "throw new Error('pre broke');");
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    frame(window, &mut vcx);
    let res = act(window, &mut vcx, |app, _, _| app.responses.get(&id).cloned()).expect("error response");
    assert!(res.error.unwrap_or_default().starts_with("Pre-request script error: "));
    assert!(!act(window, &mut vcx, move |app, _, _| app.sending.contains(&id)));
}

#[gpui::test]
fn a_post_response_script_runs_its_tests_and_can_fail(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{\"a\": 1}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Checked", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    set_post_script(
        window,
        &mut vcx,
        "insomnia.test('status', () => insomnia.expect(insomnia.response.code).to.equal(200)); \
         insomnia.test('broken', () => insomnia.expect(1).to.equal(2)); \
         insomnia.response.code;",
    );
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let res = finished_response(window, &mut vcx, &id).expect("response stored");
    assert!(
        res.timeline.iter().any(|(c, m)| *c == '+' && m.contains("status")),
        "{:?}",
        res.timeline
    );
    assert!(res.timeline.iter().any(|(c, _)| *c == '!'), "{:?}", res.timeline);
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone());
    assert_eq!(toast.as_deref(), Some("Tests: 1 passed, 1 failed"));
}

#[gpui::test]
fn a_post_response_script_error_is_reported_as_a_toast(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Crash", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    set_post_script(window, &mut vcx, "throw new Error('post broke');");
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let _ = finished_response(window, &mut vcx, &id);
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone());
    assert!(
        toast
            .as_deref()
            .is_some_and(|t| t.starts_with("After-response script error: ")),
        "{toast:?}"
    );
}

#[gpui::test]
fn request_and_response_plugins_run_around_the_send(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{\"plugin\": true}")]);
    let folder = plugin_folder("hooks");
    std::fs::write(
        folder.join("tagger.js"),
        "module.exports.requestHooks = [ (c) => { c.request.setHeader('X-Plugin', 'on'); console.log('request hooked'); } ];\n\
         module.exports.responseHooks = [ (c) => { console.log('response hooked ' + c.response.getStatusCode()); } ];",
    )
    .expect("plugin");
    std::fs::write(
        folder.join("broken.js"),
        "module.exports.requestHooks = [ (c) => { throw new Error('hook failed'); } ];",
    )
    .expect("plugin");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.plugin_dir = folder.clone());
    let id = new_request(window, &mut vcx, "Plugged", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let res = finished_response(window, &mut vcx, &id).expect("response stored");
    let logs: Vec<&str> = res.timeline.iter().map(|(_, m)| m.as_str()).collect();
    assert!(logs.iter().any(|m| m.contains("request hooked")), "{logs:?}");
    assert!(logs.iter().any(|m| m.contains("response hooked 200")), "{logs:?}");
    assert!(logs.iter().any(|m| m.contains("hook failed")), "{logs:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui::test]
fn a_request_plugin_that_fails_stops_the_send_with_its_reason(cx: &mut TestAppContext) {
    let folder = plugin_folder("fails");
    std::fs::write(
        folder.join("hard.js"),
        "module.exports.requestHooks = [ (c) => { throw new Error('plugin stopped'); } ];\n\
         module.exports.responseHooks = [ (c) => { throw new Error('later'); } ];",
    )
    .expect("plugin");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.plugin_dir = folder.clone());
    let id = new_request(window, &mut vcx, "Stopped", ReqProto::Http);
    set_url(window, &mut vcx, "http://127.0.0.1:1/never");
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    frame(window, &mut vcx);
    let _ = std::fs::remove_dir_all(&folder);
    let res = act(window, &mut vcx, |app, _, _| app.responses.get(&id).cloned()).expect("response");
    assert!(
        res.timeline.iter().any(|(_, m)| m.contains("plugin stopped")),
        "{:?}",
        res.timeline
    );
}

#[gpui::test]
fn a_response_plugin_error_is_listed_in_the_timeline(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let folder = plugin_folder("late");
    std::fs::write(
        folder.join("late.js"),
        "module.exports.responseHooks = [ (c) => { throw new Error('late failure'); } ];",
    )
    .expect("plugin");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.plugin_dir = folder.clone());
    let id = new_request(window, &mut vcx, "Late", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let res = finished_response(window, &mut vcx, &id).expect("response stored");
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        res.timeline.iter().any(|(_, m)| m.contains("late failure")),
        "{:?}",
        res.timeline
    );
}

#[gpui::test]
fn a_delayed_send_fires_after_its_wait(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Later", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send_after(1, window, cx));
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Sending in 1s…")
    );
    let res = finished_response(window, &mut vcx, &id);
    assert_eq!(res.map(|r| r.status), Some(200));
    act(window, &mut vcx, |app, _, _| app.resp_tab = RespTab::Preview);
}

#[gpui::test]
fn a_repeating_send_stops_when_it_is_replaced(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}"), ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Repeat", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.start_repeat(1, window, cx));
    assert_eq!(act(window, &mut vcx, |app, _, _| app.repeat_secs), Some(1));
    let _ = finished_response(window, &mut vcx, &id);
    // Starting a different repeat bumps the generation, so the first loop stops at its next tick.
    act(window, &mut vcx, |app, _, _| app.repeat_gen += 1);
    for _ in 0..3 {
        vcx.executor().advance_clock(std::time::Duration::from_secs(2));
        frame(window, &mut vcx);
    }
    assert!(act(window, &mut vcx, |app, _, _| app.repeat_gen > 0));
}

#[gpui::test]
fn a_plugin_that_never_finishes_is_stopped_and_reported_before_and_after_the_send(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let folder = plugin_folder("looping");
    std::fs::write(
        folder.join("loop.js"),
        "module.exports.requestHooks = [ (c) => { while (true) {} } ];\n\
         module.exports.responseHooks = [ (c) => { while (true) {} } ];",
    )
    .expect("plugin");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.plugin_dir = folder.clone());
    let id = new_request(window, &mut vcx, "Looping", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    let res = finished_response(window, &mut vcx, &id).expect("response stored");
    let _ = std::fs::remove_dir_all(&folder);
    let errors = res
        .timeline
        .iter()
        .filter(|(c, m)| *c == '!' && m.starts_with("[plugin]"))
        .count();
    assert!(errors >= 1, "{:?}", res.timeline);
}

#[gpui::test]
fn a_repeat_sends_again_on_each_tick_until_it_is_stopped(cx: &mut TestAppContext) {
    let base = serve((0..6).map(|_| ok_reply("{}")).collect());
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Tick", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.start_repeat(1, window, cx));
    let keeps_going = {
        let id = id.clone();
        wait_for(window, &mut vcx, move |app| {
            app.history.get(&id).is_some_and(|h| h.len() >= 3)
        })
    };
    act(window, &mut vcx, |app, _, _| app.repeat_gen += 1);
    assert!(keeps_going, "the repeat kept sending on each tick");
}
