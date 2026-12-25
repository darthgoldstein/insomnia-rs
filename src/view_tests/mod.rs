//! View tests: the real `Rustomnia` root rendered in a gpui test window, driven through its state and events.

use crate::app::{Modal, NameKind, Rustomnia};
use crate::model::ReqProto;
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

mod auth_ui;
mod body_actions;
mod code_modal;
mod collections;
mod dashboard_ui;
mod e2e;
mod env_flow;
mod error_arms;
mod focus_edges;
mod folder_settings;
mod git_ui;
mod graphql_ui;
mod grpc_ui;
/// Open the app in a test window and render its first frame.
mod host;
mod input_events;
mod inputs;
mod interactions;
mod kv_edges;
mod missing_targets;
mod mock_ui;
mod mock_workspace;
mod modal_edges;
mod modal_flows;
mod modals;
mod nested_envs;
mod pane_ui;
mod realtime;
mod render;
mod request_settings;
mod request_tabs_ui;
mod request_view;
mod response_flows;
mod rows;
mod runner_flows;
mod sending;
mod sending_paths;
mod settings_ui;
mod sidebar_ui;
mod small_gaps;
#[cfg(feature = "screenshots")]
mod snapshots;
mod tabs_ui;
mod tools;
mod tools_flows;
mod tree_flows;
mod url_pills;
mod views_ui;
mod workspace;

pub(crate) fn open_app(cx: &mut TestAppContext) -> (WindowHandle<Rustomnia>, VisualTestContext) {
    cx.update(gpui_component::init);
    let window = cx.add_window(Rustomnia::new);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    frame(window, &mut vcx);
    (window, vcx)
}

/// Re-render the root after a state change.
fn frame(_window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
}

/// Replace the open modal and render it.
fn show_modal(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, modal: Option<Modal>) {
    let _ = window.update(vcx, |app, _, cx| {
        app.modal = modal;
        cx.notify();
    });
    frame(window, vcx);
}

/// Run `f` against the app inside its window, with the window and context it would receive from gpui.
pub(crate) fn act<R>(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    f: impl FnOnce(&mut Rustomnia, &mut gpui::Window, &mut gpui::Context<Rustomnia>) -> R,
) -> R {
    window
        .update(vcx, |app, window, cx| f(app, window, cx))
        .expect("window is open")
}

/// One-shot loopback HTTP server: answers each request with the next canned response, closing each connection.
fn serve(responses: Vec<String>) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for reply in responses {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            // The request head arrives in one write on loopback, so one read is enough to drain it.
            let mut chunk = [0u8; 4096];
            let _ = stream.read(&mut chunk);
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    format!("http://{addr}")
}

fn ok_reply(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Render frames until `ready` holds or a few seconds pass; background work finishes on its own threads.
fn wait_for(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    mut ready: impl FnMut(&mut Rustomnia) -> bool,
) -> bool {
    let mut reached = false;
    for _ in 0..400 {
        // Timers in the app fire on the test clock, so move it forward each time around.
        vcx.executor().advance_clock(std::time::Duration::from_millis(100));
        frame(window, vcx);
        if act(window, vcx, |app, _, _| ready(app)) {
            reached = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    reached
}

/// A response with headers, cookies, a timeline and a JSON body, so every response tab has content.
fn sample_response(url: &str) -> crate::http::Response {
    use crate::http::Response;
    use crate::model::Cookie;
    Response {
        status: 200,
        body_file: None,
        sent_body: vec![],
        status_text: "OK".into(),
        headers: vec![
            ("content-type".into(), "application/json".into()),
            ("set-cookie".into(), "sid=1".into()),
        ],
        body: br#"{"items":[{"id":1,"name":"one"},{"id":2,"name":"two"}]}"#.to_vec(),
        elapsed_ms: 12,
        size: 52,
        timeline: vec![
            ('*', "Preparing request".into()),
            ('>', "GET /x HTTP/1.1".into()),
            ('<', "HTTP/1.1 200 OK".into()),
            ('+', "✓ status is 200".into()),
            ('!', "✗ body has a name".into()),
        ],
        cookies: vec![Cookie {
            domain: "a.test".into(),
            path: "/".into(),
            name: "sid".into(),
            value: "1".into(),
        }],
        url: url.into(),
        at: 0,
        error: None,
    }
}
