//! The mock server, runner and client certificate dialogs: ports, start and stop, routes, the runner button, and certificate rows.

use super::request_view::click;
use super::*;
use crate::app::Modal;
use crate::model::ClientCert;
use std::path::PathBuf;

fn route_id(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> String {
    act(window, vcx, |app, _, _| app.ws().expect("ws").mock_routes[0].id.clone())
}

#[gpui::test]
fn the_mock_dialog_moves_the_port_and_starts_and_stops_the_server(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Mocks", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Mock));
    frame(window, &mut vcx);
    let port = act(window, &mut vcx, |app, _, _| app.data.settings.mock_port);
    click(window, &mut vcx, "mock-p+");
    let up = act(window, &mut vcx, |app, _, _| app.data.settings.mock_port);
    assert_eq!(up, port + 1);
    click(window, &mut vcx, "mock-p-");
    assert_eq!(act(window, &mut vcx, |app, _, _| app.data.settings.mock_port), port);

    click(window, &mut vcx, "mock-start");
    assert!(
        act(window, &mut vcx, |app, _, _| app.mock.is_some()),
        "the server started"
    );
    frame(window, &mut vcx);
    click(window, &mut vcx, "mock-stop");
    assert!(
        act(window, &mut vcx, |app, _, _| app.mock.is_none()),
        "the server stopped"
    );
}

#[gpui::test]
fn a_busy_mock_port_is_reported_in_a_toast(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Busy", window, cx)
    });
    let held = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = held.local_addr().expect("addr").port();
    act(window, &mut vcx, move |app, _, _| {
        app.data.settings.mock_port = port;
        app.modal = Some(Modal::Mock);
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "mock-start");
    assert!(act(window, &mut vcx, |app, _, _| app.mock.is_none()));
    assert!(
        act(window, &mut vcx, |app, _, _| app.toast.is_some()),
        "the failure is reported"
    );
}

#[gpui::test]
fn routes_can_be_added_toggled_and_deleted(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Routes", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Mock));
    frame(window, &mut vcx);
    // An empty path is refused.
    click(window, &mut vcx, "mock-add");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Enter a path, e.g. /users/:id")
    );

    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[0].update(cx, |s, cx| s.set_value("post".to_string(), window, cx));
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("users/:id".to_string(), window, cx));
        app.mock_inputs[2].update(cx, |s, cx| s.set_value("201".to_string(), window, cx));
        app.modal_editor
            .update(cx, |s, cx| s.set_value("{\"ok\": true}".to_string(), window, cx));
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "mock-add");
    let (path, status, content_type) = act(window, &mut vcx, |app, _, _| {
        let r = &app.ws().expect("ws").mock_routes[0];
        (r.path.clone(), r.status, r.content_type.clone())
    });
    assert_eq!(
        (path.as_str(), status, content_type.as_str()),
        ("/users/:id", 201, "application/json")
    );

    let id = route_id(window, &mut vcx);
    let toggle: &'static str = Box::leak(format!("mr-{id}").into_boxed_str());
    let delete: &'static str = Box::leak(format!("mrd-{id}").into_boxed_str());
    click(window, &mut vcx, toggle);
    assert!(!act(window, &mut vcx, |app, _, _| app.ws().expect("ws").mock_routes[0]
        .enabled));
    click(window, &mut vcx, delete);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .expect("ws")
        .mock_routes
        .is_empty()));
}

#[gpui::test]
fn the_runner_lists_requests_and_runs_again(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Runner", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Runnable", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Runner));
    frame(window, &mut vcx);
    // Rows appear once a run has produced results.
    click(window, &mut vcx, "run-again");
    wait_for(window, &mut vcx, |app| !app.runner_running);
    frame(window, &mut vcx);
    click(window, &mut vcx, "run-row-0");
    assert!(
        act(window, &mut vcx, |app, _, _| app.modal.is_some()),
        "the runner stays open"
    );
    click(window, &mut vcx, "m-done");
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
}

#[gpui::test]
fn client_certificates_are_added_toggled_and_removed(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Certs", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Certs));
    frame(window, &mut vcx);
    click(window, &mut vcx, "cert-add");
    assert!(
        act(window, &mut vcx, |app, _, _| app.toast.is_some()),
        "both files are required"
    );

    act(window, &mut vcx, |app, window, cx| {
        app.cert_inputs[1].update(cx, |s, cx| s.set_value("api.test".to_string(), window, cx));
        app.cert_inputs[2].update(cx, |s, cx| s.set_value("/tmp/c.pem".to_string(), window, cx));
        app.cert_inputs[3].update(cx, |s, cx| s.set_value("/tmp/k.pem".to_string(), window, cx));
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "cert-add");
    let cert: ClientCert = act(window, &mut vcx, |app, _, _| {
        app.ws().expect("ws").client_certs[0].clone()
    });
    assert_eq!(cert.host, "api.test");
    let toggle: &'static str = Box::leak(format!("ct-{}", cert.id).into_boxed_str());
    let delete: &'static str = Box::leak(format!("ctd-{}", cert.id).into_boxed_str());
    click(window, &mut vcx, toggle);
    assert!(!act(window, &mut vcx, |app, _, _| app.ws().expect("ws").client_certs
        [0]
    .enabled));
    click(window, &mut vcx, delete);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .expect("ws")
        .client_certs
        .is_empty()));

    // A PEM certificate needs its key file.
    act(window, &mut vcx, |app, window, cx| {
        app.toast = None;
        app.cert_inputs[2].update(cx, |s, cx| s.set_value("/tmp/c.pem".to_string(), window, cx));
    });
    click(window, &mut vcx, "cert-add");
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert!(toast.contains(".p12"), "{toast}");

    // A bundle needs no key file, and keeps its passphrase.
    act(window, &mut vcx, |app, window, cx| {
        app.cert_inputs[2].update(cx, |s, cx| s.set_value("/tmp/client.p12".to_string(), window, cx));
        app.cert_inputs[4].update(cx, |s, cx| s.set_value("pw".to_string(), window, cx));
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("pick-2").is_some());
    click(window, &mut vcx, "cert-add");
    let cert: ClientCert = act(window, &mut vcx, |app, _, _| {
        app.ws().expect("ws").client_certs[0].clone()
    });
    assert_eq!(
        (cert.cert.as_str(), cert.key.as_str(), cert.passphrase.as_str()),
        ("/tmp/client.p12", "", "pw")
    );
    let cleared = act(window, &mut vcx, |app, _, cx| {
        app.cert_inputs[4].read(cx).value().to_string()
    });
    assert!(cleared.is_empty(), "the passphrase field is cleared");
}

#[gpui::test]
fn choosing_a_certificate_file_fills_its_field(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Picker", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Certs));
    frame(window, &mut vcx);
    click(window, &mut vcx, "pick-2");
    vcx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/etc/ssl/picked.pem")]));
    frame(window, &mut vcx);
    let value = act(window, &mut vcx, |app, _, cx| {
        app.cert_inputs[2].read(cx).value().to_string()
    });
    assert_eq!(value, "/etc/ssl/picked.pem");
}

#[gpui::test]
fn a_mock_route_without_json_is_served_as_text_with_its_path_rooted(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Routes", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_mock(window, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("status".to_string(), window, cx));
        app.modal_editor
            .update(cx, |s, cx| s.set_value("hello".to_string(), window, cx));
        app.run_action(crate::app::MenuAction::AddMockRoute, window, cx);
    });
    let route = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| w.mock_routes.last().cloned())
    })
    .expect("route added");
    assert_eq!(route.path, "/status");
    assert_eq!(route.content_type, "text/plain");
    assert_eq!(route.method, "GET");
}
