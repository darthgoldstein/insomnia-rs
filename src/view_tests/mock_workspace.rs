//! Mock servers as their own kind of workspace: created from the dashboard, shown as one page of routes, and
//! marked on their dashboard card while they run.

use super::request_view::click;
use super::*;

#[gpui::test]
fn a_mock_server_is_created_from_the_dashboard_and_runs_from_its_page(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    frame(window, &mut vcx);
    click(window, &mut vcx, "dash-new");
    frame(window, &mut vcx);
    click(window, &mut vcx, "menu-item-1");
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.modal_input
            .update(cx, |s, cx| s.set_value("Payments mock".to_string(), window, cx));
        app.confirm_modal(window, cx);
    });
    frame(window, &mut vcx);
    let (mock, name) = act(window, &mut vcx, |app, _, _| {
        let w = app.ws().expect("the new mock is open");
        (w.is_mock(), w.name.clone())
    });
    assert!(mock);
    assert_eq!(name, "Payments mock");
    assert!(
        vcx.debug_bounds("mock-body").is_some(),
        "the page is the mock server's routes"
    );

    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("/charges".to_string(), window, cx));
        app.data.settings.mock_port = 0;
    });
    click(window, &mut vcx, "mock-add");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ws().map(|w| w.mock_routes.len())),
        Some(1)
    );
    frame(window, &mut vcx);
    click(window, &mut vcx, "mock-start");
    let port = act(window, &mut vcx, |app, _, _| app.mock.as_ref().map(|m| m.port)).expect("running");
    let id = act(window, &mut vcx, |app, _, _| app.cur_ws.clone());
    assert_eq!(act(window, &mut vcx, |app, _, _| app.mock_ws.clone()), id);

    // The dashboard card says it is a mock server and that it is running.
    act(window, &mut vcx, |app, _, cx| app.go_dashboard(cx));
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("ws-running-0").is_some());
    assert!(port > 0);

    // Another workspace's mock page shows the server as running elsewhere, and starting there moves it.
    act(window, &mut vcx, |app, window, cx| {
        app.create_mock("Second", window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "mock-start");
    let second = act(window, &mut vcx, |app, _, _| app.cur_ws.clone());
    assert_eq!(act(window, &mut vcx, |app, _, _| app.mock_ws.clone()), second);
    click(window, &mut vcx, "mock-stop");
    assert!(act(window, &mut vcx, |app, _, _| app.mock.is_none()
        && app.mock_ws.is_none()));
}

#[gpui::test]
fn a_running_mock_shows_as_elsewhere_on_another_mock_page(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.data.settings.mock_port = 0;
        app.create_mock("First", window, cx);
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "mock-start");
    act(window, &mut vcx, |app, window, cx| app.create_mock("Other", window, cx));
    frame(window, &mut vcx);
    assert!(
        vcx.debug_bounds("mock-start").is_some(),
        "this page shows its own server as stopped"
    );
    // Adding a route here does not change what the running server serves.
    act(window, &mut vcx, |app, window, cx| {
        app.mock_inputs[1].update(cx, |s, cx| s.set_value("/other".to_string(), window, cx));
    });
    click(window, &mut vcx, "mock-add");
    let served = act(window, &mut vcx, |app, _, _| {
        app.mock.as_ref().map(|m| m.routes.lock().unwrap().len())
    });
    assert_eq!(served, Some(0));
}
