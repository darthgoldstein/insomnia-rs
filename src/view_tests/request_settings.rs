//! The per-request settings dialog (Settings in a request's sidebar menu) and its switches.
use super::request_view::click;
use super::sending_paths::new_request;
use super::*;
use crate::app::{MenuAction, Modal};
use crate::model::{ItemKind, ReqProto};

/// The request with `id` in the open workspace, read through the app.
fn request(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, id: &str) -> (bool, bool, bool) {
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
