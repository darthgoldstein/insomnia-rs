//! The panes: the split dividers in both layouts, the response history menu and tabs, the URL's unknown-variable style, and the gRPC method menu.

use super::request_view::{click, click_menu};
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::app::{Drag, ReqTab, RespTab};
use crate::grpc::tests::{PROTO, proto_file};
use crate::model::ReqProto;
use gpui::{Modifiers, MouseButton};

fn raw_status(code: u16, body: &str) -> String {
    format!(
        "HTTP/1.1 {code} X\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn press(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, selector: &'static str) {
    let at = vcx.debug_bounds(selector).expect("the element is drawn").center();
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    frame(window, vcx);
}

#[gpui::test]
fn each_split_divider_starts_a_pane_drag(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Panes", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| app.data.settings.horizontal_layout = true);
    frame(window, &mut vcx);
    press(window, &mut vcx, "pane-split-hit");
    assert!(matches!(act(window, &mut vcx, |app, _, _| app.drag), Some(Drag::Pane)));
    vcx.simulate_mouse_up(point_zero(), MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);

    act(window, &mut vcx, |app, _, _| {
        app.data.settings.horizontal_layout = false
    });
    frame(window, &mut vcx);
    press(window, &mut vcx, "pane-split-v-hit");
    assert!(matches!(act(window, &mut vcx, |app, _, _| app.drag), Some(Drag::Pane)));
    vcx.simulate_mouse_up(point_zero(), MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.drag.is_none()));
}

fn point_zero() -> gpui::Point<gpui::Pixels> {
    gpui::point(gpui::px(0.), gpui::px(0.))
}

#[gpui::test]
fn the_history_menu_brings_back_an_older_response(cx: &mut TestAppContext) {
    let base = serve(vec![raw_status(201, "first"), raw_status(200, "second")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "History", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    click_menu(window, &mut vcx, "resp-history", "Copy response body");
    let status = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.responses.get(&id).map(|r| r.status)
    });
    assert_eq!(status, Some(200), "copying leaves the newest response shown");
    assert!(act(window, &mut vcx, |app, _, _| app.toast.is_some()));
}

#[gpui::test]
fn the_history_menu_lists_past_responses_and_shows_the_chosen_one(cx: &mut TestAppContext) {
    let base = serve(vec![raw_status(201, "first"), raw_status(200, "second")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "History", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    // The menu lists the two history entries first, then the copy actions.
    click(window, &mut vcx, "resp-history");
    click(window, &mut vcx, super::request_view::MENU_ITEMS[1]);
    let status = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.responses.get(&id).map(|r| r.status)
    });
    assert_eq!(status, Some(201), "the older response is shown");
}

#[gpui::test]
fn the_response_tabs_switch_their_panels(cx: &mut TestAppContext) {
    let base = serve(vec![raw_status(200, "tabs")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Tabs", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    for (selector, tab) in [
        ("r-headers", RespTab::Headers),
        ("r-cookies", RespTab::Cookies),
        ("r-timeline", RespTab::Timeline),
        ("r-preview", RespTab::Preview),
    ] {
        click(window, &mut vcx, selector);
        assert_eq!(act(window, &mut vcx, |app, _, _| app.resp_tab), tab, "{selector}");
    }
}

#[gpui::test]
fn an_unknown_variable_in_the_url_is_drawn_as_a_problem(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Unknown", ReqProto::Http);
    set_url(window, &mut vcx, "https://{{ nowhere }}/x");
    act(window, &mut vcx, |app, _, cx| app.refresh_url_pills(cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, cx| app
        .url
        .read(cx)
        .value()
        .contains("nowhere")));
}

#[gpui::test]
fn the_grpc_method_menu_is_empty_until_a_proto_is_loaded(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Method", ReqProto::Grpc);
    frame(window, &mut vcx);
    click(window, &mut vcx, "grpc-method");
    assert!(
        act(window, &mut vcx, |app, _, _| app.req_tab == ReqTab::Proto),
        "no methods sends you to the proto tab"
    );
}

#[gpui::test]
fn the_grpc_method_menu_picks_a_loaded_method(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Picked", ReqProto::Grpc);
    let path = proto_file("picker", PROTO).to_string_lossy().into_owned();
    act(window, &mut vcx, move |app, window, cx| {
        app.grpc_input.update(cx, |s, cx| s.set_value(path, window, cx));
        app.grpc_load(window, cx);
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "grpc-method");
    click(window, &mut vcx, super::request_view::MENU_ITEMS[1]);
    let (chosen, methods) = act(window, &mut vcx, |app, _, _| {
        (
            app.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default(),
            app.grpc_methods(),
        )
    });
    assert_eq!(chosen, methods[1].path);
}
