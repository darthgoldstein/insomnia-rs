//! End-to-end flows through the app: a WebSocket echo and the built-in mock server, each driven from a
//! request in the workspace through the app's own actions, against a server started in-process.

use super::*;
use crate::app::MenuAction;
use crate::model::{MockRoute, ReqProto};
use std::net::TcpListener;

/// Type the WebSocket message into the body editor, as a user would; sending commits it into the request.
fn set_body(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, body: &str) {
    let body = body.to_string();
    act(window, vcx, move |app, window, cx| {
        app.body.update(cx, |s, cx| s.set_value(body, window, cx));
    });
}

/// Loopback WebSocket server that echoes every text message back, until the client goes away.
fn ws_echo_server() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        while let Ok((s, _)) = l.accept() {
            std::thread::spawn(move || {
                let Ok(mut ws) = tungstenite::accept(s) else { return };
                while let Ok(m) = ws.read() {
                    if let tungstenite::Message::Text(t) = m {
                        let _ = ws.send(tungstenite::Message::text(format!("echo: {t}")));
                    }
                }
            });
        }
    });
    port
}

#[gpui::test]
fn a_websocket_request_connects_sends_and_receives_the_echo(cx: &mut TestAppContext) {
    let port = ws_echo_server();
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Socket e2e", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Chat", None, ReqProto::Ws, window, cx)
    });
    frame(window, &mut vcx);
    let id = act(window, &mut vcx, |app, _, _| app.active_id().unwrap_or_default());
    act(window, &mut vcx, |app, window, cx| {
        app.url.update(cx, |s, cx| {
            s.set_value(format!("ws://127.0.0.1:{port}/chat"), window, cx)
        });
    });
    frame(window, &mut vcx);

    // `ws_toggle` also starts a task that the connection thread wakes; the gpui test scheduler rejects
    // cross-thread wake-ups, so the connection is opened here with a wake channel nothing listens to.
    // The connect path itself is covered by the WebSocket unit tests against local servers.
    let url = format!("ws://127.0.0.1:{port}/chat");
    act(window, &mut vcx, move |app, _, _| {
        let (wake, _) = futures::channel::mpsc::unbounded();
        app.ws_conns.insert(
            app.active_id().unwrap_or_default(),
            crate::ws::WsConn::connect(url, vec![], wake),
        );
    });
    assert!(
        wait_for(window, &mut vcx, |app| app
            .ws_open(&app.active_id().unwrap_or_default())),
        "the socket opens"
    );

    set_body(window, &mut vcx, "hello app");
    act(window, &mut vcx, |app, _, cx| app.ws_send(cx));
    let echoed = wait_for(window, &mut vcx, |app| {
        app.ws_conns.get(&app.active_id().unwrap_or_default()).is_some_and(|c| {
            c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(_, m)| m == "echo: hello app")
        })
    });
    assert!(echoed, "the echo arrives in the log");

    // toggling again disconnects
    act(window, &mut vcx, |app, window, cx| app.ws_toggle(window, cx));
    frame(window, &mut vcx);
    assert!(!act(window, &mut vcx, |app, _, _| app.ws_conns.contains_key(&id)));
}

#[gpui::test]
fn a_request_to_the_mock_server_is_answered_from_its_routes(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Mock e2e", window, cx)
    });
    // port 0: the operating system picks a free one, so the test never collides with a running app
    act(window, &mut vcx, |app, _, _| app.data.settings.mock_port = 0);
    act(window, &mut vcx, |app, _, _| {
        if let Some(w) = app.ws_mut() {
            w.mock_routes.push(MockRoute {
                id: "r1".into(),
                method: "GET".into(),
                path: "/users/:id".into(),
                status: 201,
                body: "{\"found\":true}".into(),
                content_type: "application/json".into(),
                enabled: true,
            });
        }
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(MenuAction::MockToggle, window, cx)
    });
    frame(window, &mut vcx);
    let port = act(window, &mut vcx, |app, _, _| app.mock.as_ref().map(|m| m.port)).expect("mock is running");

    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Lookup", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.url.update(cx, |s, cx| {
            s.set_value(format!("http://127.0.0.1:{port}/users/42?x=1"), window, cx)
        });
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));

    assert!(
        wait_for(window, &mut vcx, |app| !app.responses.is_empty()),
        "a response arrives"
    );
    let (status, body) = act(window, &mut vcx, |app, _, _| {
        let r = app.responses.values().next().expect("response");
        (r.status, String::from_utf8_lossy(&r.body).to_string())
    });
    assert_eq!(status, 201);
    assert_eq!(body, "{\"found\":true}");

    let hits = act(window, &mut vcx, |app, _, _| {
        app.mock
            .as_ref()
            .map(|m| m.hits.lock().unwrap().clone())
            .unwrap_or_default()
    });
    assert!(hits.iter().any(|h| h == "GET /users/42?x=1"), "{hits:?}");

    act(window, &mut vcx, |app, window, cx| {
        app.run_action(MenuAction::MockToggle, window, cx)
    });
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.mock.is_none()),
        "the server stops"
    );
}

#[gpui::test]
fn an_unmatched_request_to_the_mock_server_gets_a_404_in_the_app(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Mock 404", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.data.settings.mock_port = 0);
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(MenuAction::MockToggle, window, cx)
    });
    frame(window, &mut vcx);
    let port = act(window, &mut vcx, |app, _, _| app.mock.as_ref().map(|m| m.port)).expect("mock is running");
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Nothing", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.url.update(cx, |s, cx| {
            s.set_value(format!("http://127.0.0.1:{port}/absent"), window, cx)
        });
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    assert!(wait_for(window, &mut vcx, |app| !app.responses.is_empty()));
    let (status, body) = act(window, &mut vcx, |app, _, _| {
        let r = app.responses.values().next().expect("response");
        (r.status, String::from_utf8_lossy(&r.body).to_string())
    });
    assert_eq!(status, 404);
    assert!(body.contains("no mock route for GET /absent"), "{body}");
}
