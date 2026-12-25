//! The per-request settings dialog (Settings in a request's sidebar menu) and its switches.
use super::request_view::click;
use super::sending_paths::new_request;
use super::*;
use crate::app::{MenuAction, Modal};
use crate::model::{ItemKind, ReqProto};

/// The request with `id` in the open workspace, read through the app.
fn request(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str) -> (bool, bool, bool) {
    let id = id.to_string();
    act(window, vcx, move |app, _, _| {
        let r = app
            .ws()
            .and_then(|w| w.item(&id))
            .and_then(|i| match &i.kind {
                ItemKind::Request(r) => Some(r.clone()),
                _ => None,
            })
            .expect("the request exists");
        (r.follow_redirects, r.send_cookies, r.store_cookies)
    })
}

#[gpui::test]
fn the_request_settings_switches_toggle_only_their_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Settings", ReqProto::Http);
    let other = new_request(window, &mut vcx, "Other", ReqProto::Http);
    let before = request(window, &mut vcx, &id);
    assert_eq!(before, (true, true, true), "new requests keep every switch on");

    act(window, &mut vcx, {
        let id = id.clone();
        move |app, window, cx| app.run_action(MenuAction::ItemSettings(id), window, cx)
    });
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::RequestSettings(_))
    ));

    click(window, &mut vcx, "rq-redir");
    assert_eq!(request(window, &mut vcx, &id), (false, true, true));
    click(window, &mut vcx, "rq-sendc");
    assert_eq!(request(window, &mut vcx, &id), (false, false, true));
    click(window, &mut vcx, "rq-storec");
    assert_eq!(request(window, &mut vcx, &id), (false, false, false));
    click(window, &mut vcx, "rq-storec");
    assert_eq!(request(window, &mut vcx, &id), (false, false, true));
    assert_eq!(
        request(window, &mut vcx, &other),
        (true, true, true),
        "other requests are untouched"
    );
}

#[gpui::test]
fn the_request_settings_dialog_for_a_request_that_is_gone_renders_empty(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(MenuAction::ItemSettings("missing".into()), window, cx)
    });
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::RequestSettings(_))
    ));
}

fn request_proxy(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str) -> Option<String> {
    let id = id.to_string();
    act(window, vcx, move |app, _, _| {
        app.ws()
            .and_then(|w| w.item(&id))
            .and_then(|i| i.req())
            .and_then(|r| r.proxy.clone())
    })
}

#[gpui::test]
fn a_request_can_use_the_app_proxy_none_or_its_own(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Proxied", ReqProto::Http);
    act(window, &mut vcx, {
        let id = id.clone();
        move |app, window, cx| app.run_action(MenuAction::ItemSettings(id), window, cx)
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("rq-proxy-app").is_some());
    assert_eq!(request_proxy(window, &mut vcx, &id), None);

    click(window, &mut vcx, "rq-proxy-none");
    assert_eq!(request_proxy(window, &mut vcx, &id), Some(String::new()));

    click(window, &mut vcx, "rq-proxy-custom");
    frame(window, &mut vcx);
    inputs::focus_input(window, &mut vcx, |app| app.req_proxy_input.clone());
    vcx.simulate_input("http://proxy.local:3128");
    frame(window, &mut vcx);
    assert_eq!(
        request_proxy(window, &mut vcx, &id).as_deref(),
        Some("http://proxy.local:3128")
    );

    // Opening the settings again shows the address it has.
    act(window, &mut vcx, |app, _, _| app.modal = None);
    act(window, &mut vcx, {
        let id = id.clone();
        move |app, window, cx| app.run_action(MenuAction::ItemSettings(id), window, cx)
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.req_proxy_custom));
    assert_eq!(
        act(window, &mut vcx, |app, _, cx| app
            .req_proxy_input
            .read(cx)
            .value()
            .to_string()),
        "http://proxy.local:3128"
    );

    click(window, &mut vcx, "rq-proxy-app");
    assert_eq!(request_proxy(window, &mut vcx, &id), None);
    // Typing in the address field while the app setting is chosen changes nothing.
    inputs::focus_input(window, &mut vcx, |app| app.req_proxy_input.clone());
    vcx.simulate_input("x");
    frame(window, &mut vcx);
    assert_eq!(request_proxy(window, &mut vcx, &id), None);
}

#[gpui::test]
fn a_request_with_no_proxy_skips_a_broken_app_proxy(cx: &mut TestAppContext) {
    use super::sending_paths::{finished_response, set_url};
    let base = serve(vec![ok_reply("{}"), ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Direct", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, _, _| {
        app.data.settings.proxy = "http://127.0.0.1:1".into()
    });
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.proxy = Some(String::new()))
    });
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &id).expect("response");
    assert_eq!(res.status, 200, "{:?}", res.error);

    // Its own proxy (here the same test server, which answers anything) is used instead of the app's.
    act(window, &mut vcx, |app, _, _| app.responses.clear());
    let own = base.clone();
    act(window, &mut vcx, move |app, _, cx| {
        app.mutate_req(cx, |r| r.proxy = Some(own))
    });
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &id).expect("response");
    assert_eq!(res.status, 200, "{:?}", res.error);
    assert!(res.timeline.iter().any(|(_, l)| l.contains("Using proxy")));
}
