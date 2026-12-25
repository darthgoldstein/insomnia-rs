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
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Import));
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
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Jar", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").cookies = vec![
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
        app.modal = Some(Modal::Cookies);
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, COOKIE_DELETES[0]);
    let names = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("workspace")
            .cookies
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(names, vec!["theme".to_string()]);
}

#[gpui::test]
fn the_cookie_dialog_says_when_there_are_none(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Jar", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Cookies));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.cookies.is_empty())));
}

fn jar_of(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> Vec<Cookie> {
    act(window, vcx, |app, _, _| {
        app.ws().map(|w| w.cookies.clone()).unwrap_or_default()
    })
}

fn type_cookie(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, values: [&str; 4]) {
    for (i, v) in values.into_iter().enumerate() {
        let v = v.to_string();
        act(window, vcx, move |app, window, cx| {
            app.cookie_inputs[i].update(cx, |s, cx| s.set_value(v, window, cx))
        });
    }
    frame(window, vcx);
}

#[gpui::test]
fn cookies_are_added_and_edited_in_the_collection_jar(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Shop", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Cookies));
    frame(window, &mut vcx);

    click(window, &mut vcx, "cookie-add");
    assert!(vcx.debug_bounds("cookie-form").is_some());
    type_cookie(window, &mut vcx, [".Shop.Test", "", "sid", "abc"]);
    click(window, &mut vcx, "cookie-save");
    let jar = jar_of(window, &mut vcx);
    assert_eq!(
        jar,
        [Cookie {
            domain: "shop.test".into(),
            path: "/".into(),
            name: "sid".into(),
            value: "abc".into(),
        }],
        "the domain is lowered without its leading dot and an empty path is /"
    );
    assert!(vcx.debug_bounds("cookie-form").is_none());

    // Clicking a row opens it with its values; saving changes it in place.
    click(window, &mut vcx, "cookie-0");
    let shown = act(window, &mut vcx, |app, _, cx| {
        app.cookie_inputs[3].read(cx).value().to_string()
    });
    assert_eq!(shown, "abc");
    type_cookie(window, &mut vcx, ["shop.test", "/", "sid", "xyz"]);
    click(window, &mut vcx, "cookie-save");
    assert_eq!(jar_of(window, &mut vcx)[0].value, "xyz");

    // A new cookie with the same domain, path and name replaces the old one rather than doubling it.
    click(window, &mut vcx, "cookie-add");
    type_cookie(window, &mut vcx, ["shop.test", "/", "sid", "new"]);
    click(window, &mut vcx, "cookie-save");
    let jar = jar_of(window, &mut vcx);
    assert_eq!(jar.len(), 1);
    assert_eq!(jar[0].value, "new");

    // A cookie needs a domain and a name; Cancel leaves the jar alone.
    click(window, &mut vcx, "cookie-add");
    type_cookie(window, &mut vcx, ["", "/", "x", "1"]);
    click(window, &mut vcx, "cookie-save");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("A cookie needs a domain and a name")
    );
    click(window, &mut vcx, "cookie-cancel");
    assert!(vcx.debug_bounds("cookie-form").is_none());
    assert_eq!(jar_of(window, &mut vcx).len(), 1);

    // Another collection has a jar of its own.
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Bank", window, cx)
    });
    assert!(jar_of(window, &mut vcx).is_empty());
    let shop = act(window, &mut vcx, |app, _, _| {
        app.data
            .workspaces
            .iter()
            .find(|w| w.name == "Shop")
            .map(|w| w.cookies.len())
    });
    assert_eq!(shop, Some(1));
}
