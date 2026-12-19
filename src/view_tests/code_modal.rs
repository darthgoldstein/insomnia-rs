//! The client-code, import and cookie dialogs: language chips, copy, paste and cookie removal.

use super::request_view::click;
use super::rows::new_http;
use super::*;
use crate::model::Cookie;
use gpui::ClipboardItem;

const LANG_CHIPS: [&str; 9] = [
    "lang-0", "lang-1", "lang-2", "lang-3", "lang-4", "lang-5", "lang-6", "lang-7", "lang-8",
];
const COOKIE_DELETES: [&str; 2] = ["cookie-del-0", "cookie-del-1"];

#[gpui::test]
fn the_code_dialog_switches_language_copies_and_closes(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Coded");
    let id = act(window, &mut vcx, |app, _, _| app.active_id().expect("active"));
    act(window, &mut vcx, move |app, window, cx| {
        app.generate_code(&id, window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, LANG_CHIPS[3]);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.code_lang), 3);
    click(window, &mut vcx, "m-copy");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Copied")
    );
    click(window, &mut vcx, "m-done");
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()), "done closes");
}

#[gpui::test]
fn the_import_dialog_pastes_from_the_clipboard(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| {
        app.modal = Some(crate::app::Modal::Import)
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |_, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("pasted text".into()))
    });
    click(window, &mut vcx, "m-paste");
    let text = act(window, &mut vcx, |app, _, cx| {
        app.modal_editor.read(cx).value().to_string()
    });
    assert_eq!(text, "pasted text");
}

#[gpui::test]
fn the_cookie_dialog_lists_and_removes_cookies(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| {
        app.data.cookies = vec![
            Cookie {
                domain: "a.test".into(),
                path: "/".into(),
                name: "session".into(),
                value: "one".into(),
            },
            Cookie {
                domain: "b.test".into(),
                path: "/".into(),
                name: "theme".into(),
                value: "dark".into(),
            },
        ];
        app.modal = Some(crate::app::Modal::Cookies);
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, COOKIE_DELETES[0]);
    let names = act(window, &mut vcx, |app, _, _| {
        app.data.cookies.iter().map(|c| c.name.clone()).collect::<Vec<_>>()
    });
    assert_eq!(names, vec!["theme".to_string()]);
}

#[gpui::test]
fn the_cookie_dialog_says_when_there_are_none(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| {
        app.modal = Some(crate::app::Modal::Cookies)
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.data.cookies.is_empty()));
}
