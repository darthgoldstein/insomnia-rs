//! URL pills: a click selects the pill's text so typing replaces it, and hovering shows what it resolves to.

use super::sending_paths::{new_request, set_url};
use super::*;
use crate::app::{KvKind, PillEdit, ReqTab};
use crate::model::ReqProto;
use gpui::{Modifiers, point, px};

#[gpui::test]
fn a_url_pill_is_selected_by_a_click_and_explains_itself_on_hover(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Pills", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").base_env = r#"{"base": "https://api.test"}"#.into();
    });
    set_url(window, &mut vcx, "{{ _.base }}/orders");
    act(window, &mut vcx, |app, _, cx| app.refresh_url_pills(cx));
    frame(window, &mut vcx);
    let field = vcx.debug_bounds("url-field").expect("the URL field is drawn");
    let at = point(field.left() + px(30.), field.center().y);

    vcx.simulate_mouse_move(at, None, Modifiers::default());
    frame(window, &mut vcx);
    let preview = act(window, &mut vcx, |app, _, _| app.pill_preview.clone()).unwrap_or_default();
    assert!(preview.contains("https://api.test"), "{preview}");

    vcx.simulate_click(at, Modifiers::default());
    frame(window, &mut vcx);
    let selected = act(window, &mut vcx, |app, _, cx| app.url.read(cx).selected_range());
    assert_eq!(selected, 0..12, "the pill's text is selected");
}

#[gpui::test]
fn typing_a_percent_brace_offers_the_template_tags_and_inserts_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Tags", ReqProto::Http);
    set_url(window, &mut vcx, "https://x.test/{% u");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    frame(window, &mut vcx);
    let items = act(window, &mut vcx, |app, _, _| app.ac.clone()).expect("tags are offered");
    assert!(items.tag, "a tag, not a variable");
    assert_eq!(items.items, vec!["uuid".to_string()], "matches what was typed");

    act(window, &mut vcx, |app, window, cx| {
        app.accept_autocomplete(0, window, cx)
    });
    frame(window, &mut vcx);
    let text = act(window, &mut vcx, |app, _, cx| app.url.read(cx).value().to_string());
    assert_eq!(text, "https://x.test/{% uuid %}", "{text}");
}

fn with_env(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, _, _| {
        app.ws_mut().expect("workspace").base_env = r#"{"host": "api.test", "hour": "9", "token": "t0k"}"#.into();
    });
}

fn url_text(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> String {
    act(window, vcx, |app, _, cx| app.url.read(cx).value().to_string())
}

#[gpui::test]
fn typed_braces_in_the_url_offer_variables_under_the_field_and_the_keys_pick_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Keys", ReqProto::Http);
    with_env(window, &mut vcx);
    inputs::focus_input(window, &mut vcx, |app| app.url.clone());
    vcx.simulate_input("https://{{ ho");
    frame(window, &mut vcx);
    let ac = act(window, &mut vcx, |app, _, _| app.ac.clone()).expect("suggestions");
    assert_eq!(ac.items, ["_.host", "_.hour"]);
    let field = vcx.debug_bounds("url-field").expect("field");
    let popup = vcx.debug_bounds("ac-popup").expect("the list is drawn");
    assert!(
        popup.top() >= field.bottom(),
        "the list opens under the URL field, not over it"
    );
    assert!((popup.left() - field.left()).abs() < px(1.), "and lines up with it");

    vcx.simulate_keystrokes("down");
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ac.as_ref().map(|a| a.sel)),
        Some(1)
    );
    vcx.simulate_keystrokes("up up");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ac.as_ref().map(|a| a.sel)),
        Some(1),
        "up wraps around"
    );
    vcx.simulate_keystrokes("enter");
    frame(window, &mut vcx);
    assert_eq!(url_text(window, &mut vcx), "https://{{ _.hour }}");
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_none()));
    assert!(
        act(window, &mut vcx, |app, _, _| app.sending.is_empty()
            && app.active_id().is_some()),
        "Enter took the suggestion and did not send"
    );

    vcx.simulate_input("/{{ to");
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_some()));
    vcx.simulate_keystrokes("escape");
    assert!(
        act(window, &mut vcx, |app, _, _| app.ac.is_none()),
        "Escape closes the list"
    );
}

#[gpui::test]
fn a_header_value_offers_variables_as_you_type(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Header", ReqProto::Http);
    with_env(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.req_tab = ReqTab::Headers;
        app.add_row(KvKind::Headers, window, cx);
    });
    frame(window, &mut vcx);
    inputs::focus_input(window, &mut vcx, |app| app.headers[0].value.clone());
    vcx.simulate_input("Bearer {{ to");
    frame(window, &mut vcx);
    let ac = act(window, &mut vcx, |app, _, _| app.ac.clone()).expect("suggestions in the header value");
    assert_eq!(ac.items, ["_.token"]);
    let cell = vcx.debug_bounds("kv-value-1-0").expect("value cell");
    let popup = vcx.debug_bounds("ac-popup").expect("the list is drawn");
    assert!(popup.top() >= cell.bottom() && (popup.left() - cell.left()).abs() < px(1.));

    vcx.simulate_keystrokes("tab");
    frame(window, &mut vcx);
    let value = act(window, &mut vcx, |app, _, cx| {
        app.headers[0].value.read(cx).value().to_string()
    });
    assert_eq!(value, "Bearer {{ _.token }}");
    let saved = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.headers[0].value.clone())
    });
    assert_eq!(
        saved.as_deref(),
        Some("Bearer {{ _.token }}"),
        "the request keeps the new value"
    );

    // Leaving the field closes its list.
    vcx.simulate_input(" {{ ho");
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_some()));
    inputs::focus_input(window, &mut vcx, |app| app.url.clone());
    frame(window, &mut vcx);
    assert!(
        vcx.debug_bounds("ac-popup").is_none(),
        "the list is gone once the field loses focus"
    );
}

#[gpui::test]
fn a_clicked_pill_opens_an_editor_that_swaps_or_removes_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Edit pill", ReqProto::Http);
    with_env(window, &mut vcx);
    set_url(window, &mut vcx, "{{ _.host }}/a/{% uuid %}");
    act(window, &mut vcx, |app, _, cx| app.refresh_url_pills(cx));
    frame(window, &mut vcx);
    let field = vcx.debug_bounds("url-field").expect("the URL field is drawn");
    vcx.simulate_click(point(field.left() + px(20.), field.center().y), Modifiers::default());
    frame(window, &mut vcx);
    let edit = act(window, &mut vcx, |app, _, _| app.pill_edit.clone()).expect("the editor is open");
    assert_eq!((edit.range.clone(), edit.raw.as_str()), (0..12, "{{ _.host }}"));
    let panel = vcx.debug_bounds("pill-editor").expect("drawn");
    assert!(panel.top() >= field.top(), "it opens under the pill");

    // The options are the environment's variables in order: _.host, _.hour, _.token.
    request_view::click(window, &mut vcx, "pill-opt-2");
    assert_eq!(url_text(window, &mut vcx), "{{ _.token }}/a/{% uuid %}");
    assert!(act(window, &mut vcx, |app, _, _| app.pill_edit.is_none()));

    // A tag offers the other tags; Remove takes the pill out.
    let at = url_text(window, &mut vcx).find("{%").unwrap();
    act(window, &mut vcx, move |app, _, _| {
        app.pill_edit = Some(PillEdit {
            range: at..at + 10,
            raw: "{% uuid %}".into(),
            at: point(px(0.), px(0.)),
        })
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("pill-opt-0").is_some());
    request_view::click(window, &mut vcx, "pill-remove");
    assert_eq!(url_text(window, &mut vcx), "{{ _.token }}/a/");

    // An editor whose pill has changed since does nothing; Close just closes.
    act(window, &mut vcx, |app, _, _| {
        app.pill_edit = Some(PillEdit {
            range: 0..5,
            raw: "{{ x".into(),
            at: point(px(0.), px(0.)),
        })
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.replace_pill("{{ _.host }}", window, cx)
    });
    assert_eq!(url_text(window, &mut vcx), "{{ _.token }}/a/");
    act(window, &mut vcx, |app, _, _| {
        app.pill_edit = Some(PillEdit {
            range: 0..13,
            raw: "{{ _.token }}".into(),
            at: point(px(0.), px(0.)),
        })
    });
    frame(window, &mut vcx);
    request_view::click(window, &mut vcx, "pill-close");
    assert!(act(window, &mut vcx, |app, _, _| app.pill_edit.is_none()));
}
