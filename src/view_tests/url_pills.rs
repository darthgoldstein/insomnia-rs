//! URL pills: a click selects the pill's text so typing replaces it, and hovering shows what it resolves to.

use super::sending_paths::{new_request, set_url};
use super::*;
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
