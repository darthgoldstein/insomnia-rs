//! What happens to a response once it arrives: cookie storage, the viewer's filter, raw mode and truncation, images, the cookie tab, the preview menu and the runner.

use super::request_view::{click, click_menu};
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::app::RespTab;
use crate::model::ReqProto;

fn raw(headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn set_filter(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, text: &str) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        app.resp_filter.update(cx, |s, cx| s.set_value(text, window, cx));
        app.show_response(window, cx);
    });
    frame(window, vcx);
}

fn preview(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> String {
    act(window, vcx, |app, _, cx| app.resp_view.read(cx).value().to_string())
}

#[gpui::test]
fn cookies_are_stored_once_and_updated_in_place(cx: &mut TestAppContext) {
    let base = serve(vec![
        raw("Set-Cookie: sid=1; Path=/\r\n", "one"),
        raw("Set-Cookie: sid=2; Path=/\r\n", "two"),
    ]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Cookies", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    let values = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("workspace")
            .cookies
            .iter()
            .filter(|c| c.name == "sid")
            .map(|c| c.value.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(values, vec!["2".to_string()], "one cookie, updated to the newest value");
}

#[gpui::test]
fn cookies_are_not_stored_when_that_is_switched_off(cx: &mut TestAppContext) {
    let base = serve(vec![raw("Set-Cookie: off=1; Path=/\r\n", "x")]);
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.data.settings.store_cookies = false);
    let id = new_request(window, &mut vcx, "Off", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.cookies.is_empty())));
}

#[gpui::test]
fn the_filter_selects_json_and_reports_a_bad_filter(cx: &mut TestAppContext) {
    let base = serve(vec![raw("Content-Type: application/json\r\n", "{\"a\": {\"b\": 7}}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Filter", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    set_filter(window, &mut vcx, "$.a.b");
    assert!(
        preview(window, &mut vcx).contains('7'),
        "{:?}",
        preview(window, &mut vcx)
    );
    set_filter(window, &mut vcx, "$[");
    assert!(!preview(window, &mut vcx).is_empty(), "a bad filter shows its reason");
    set_filter(window, &mut vcx, "");
    assert!(
        preview(window, &mut vcx).contains("\"b\""),
        "clearing the filter shows the pretty body"
    );
    act(window, &mut vcx, |app, _, _| app.resp_raw = true);
    act(window, &mut vcx, |app, window, cx| app.show_response(window, cx));
    frame(window, &mut vcx);
    assert!(
        preview(window, &mut vcx).contains("{\"a\": {\"b\": 7}}"),
        "raw mode shows the body as sent"
    );
}

#[gpui::test]
fn a_failed_request_shows_its_error_in_the_viewer(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Broken", ReqProto::Http);
    set_url(window, &mut vcx, "http://127.0.0.1:1/down");
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    assert!(
        preview(window, &mut vcx).starts_with("Error: "),
        "{:?}",
        preview(window, &mut vcx)
    );
}

#[gpui::test]
fn a_very_large_body_is_truncated_in_the_viewer(cx: &mut TestAppContext) {
    let big = "a".repeat(3_100_000);
    let base = serve(vec![raw("Content-Type: text/plain\r\n", &big)]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Big", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    assert!(
        preview(window, &mut vcx).contains("… truncated"),
        "the viewer says it was cut short"
    );
}

#[gpui::test]
fn an_image_response_is_drawn_as_an_image(cx: &mut TestAppContext) {
    let base = serve(vec![raw("Content-Type: image/gif\r\n", "GIF89a")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Picture", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("resp-image").is_some(), "the image viewer is drawn");
}

#[gpui::test]
fn the_cookie_tab_says_when_there_are_none(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Jar", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| app.resp_tab = RespTab::Cookies);
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.cookies.is_empty())));
}

#[gpui::test]
fn the_preview_menu_switches_between_preview_and_raw(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![raw("Content-Type: text/plain\r\n", "hello")]);
    let id = new_request(window, &mut vcx, "Modes", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    click_menu(window, &mut vcx, "preview-mode", "Raw Data");
    assert!(act(window, &mut vcx, |app, _, _| app.resp_raw));
    click_menu(window, &mut vcx, "preview-mode", "Preview");
    assert!(!act(window, &mut vcx, |app, _, _| app.resp_raw));
    click(window, &mut vcx, "preview-mode");
    assert!(act(window, &mut vcx, |app, _, _| app.menu.is_some()), "the menu opens");
}

#[gpui::test]
fn the_runner_skips_requests_without_a_url_and_reports_failed_ones(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "No URL", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Refused", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    // run_all commits the URL input before it runs, and reloads each request from storage, so the URL
    // must be in both places.
    act(window, &mut vcx, move |app, window, cx| {
        let id = app
            .ws()
            .expect("ws")
            .items
            .iter()
            .find(|i| i.name == "Refused")
            .expect("Refused")
            .id
            .clone();
        app.select_request_force(&id, window, cx);
        app.url.update(cx, |s, cx| {
            s.set_value("http://127.0.0.1:1/down".to_string(), window, cx)
        });
        app.mutate_req(cx, |r| r.url = "http://127.0.0.1:1/down".to_string());
    });
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    frame(window, &mut vcx);
    wait_for(window, &mut vcx, |app| !app.runner_running);
    let rows = act(window, &mut vcx, |app, _, _| {
        app.runner.iter().map(|r| r.error.clone()).collect::<Vec<_>>()
    });
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].as_deref(), Some("skipped (no URL)"));
    assert!(
        rows[1]
            .as_deref()
            .is_some_and(|e| e.starts_with("error sending request")),
        "{rows:?}"
    );
}

#[gpui::test]
fn html_and_xml_responses_show_their_markup_in_the_preview(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    for (n, (content_type, body, expected)) in [
        ("text/html", "<html><body><h1>Hi</h1></body></html>", "<h1>Hi</h1>"),
        (
            "application/xml",
            "<?xml version=\"1.0\"?><note><to>Ben</to></note>",
            "<note><to>Ben</to></note>",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let base = serve(vec![raw(&format!("Content-Type: {content_type}\r\n"), body)]);
        let id = new_request(window, &mut vcx, &format!("Markup {n}"), ReqProto::Http);
        set_url(window, &mut vcx, &base);
        act(window, &mut vcx, |app, window, cx| app.send(window, cx));
        finished_response(window, &mut vcx, &id);
        frame(window, &mut vcx);
        assert!(
            vcx.debug_bounds("resp-image").is_none(),
            "{content_type} is not drawn as an image"
        );
        let shown = preview(window, &mut vcx);
        assert!(shown.contains(expected), "{content_type}: {shown}");
    }
}

#[gpui::test]
fn an_svg_response_is_drawn_as_an_image(cx: &mut TestAppContext) {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#;
    let base = serve(vec![raw("Content-Type: image/svg+xml\r\n", svg)]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Vector", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    finished_response(window, &mut vcx, &id);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("resp-image").is_some(), "the image viewer is drawn");
}
