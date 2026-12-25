//! Request-bar controls: the method and gRPC method menus, the send menu, and URL variable autocomplete driven by keyboard and mouse.

use super::rows::{env_with_host, new_http};
use super::sending_paths::{new_request, set_url};
use super::*;
use crate::app::NameKind;
use crate::model::ReqProto;
use gpui::Modifiers;

pub(super) const MENU_ITEMS: [&str; 16] = [
    "menu-item-0",
    "menu-item-1",
    "menu-item-2",
    "menu-item-3",
    "menu-item-4",
    "menu-item-5",
    "menu-item-6",
    "menu-item-7",
    "menu-item-8",
    "menu-item-9",
    "menu-item-10",
    "menu-item-11",
    "menu-item-12",
    "menu-item-13",
    "menu-item-14",
    "menu-item-15",
];
const AC_ITEMS: [&str; 8] = ["ac-0", "ac-1", "ac-2", "ac-3", "ac-4", "ac-5", "ac-6", "ac-7"];

/// Clicks the centre of a drawn element and lets the frame settle.
pub(super) fn click(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, selector: &'static str) {
    let bounds = vcx.debug_bounds(selector).expect("the element is drawn");
    vcx.simulate_click(bounds.center(), Modifiers::default());
    frame(window, vcx);
}

/// Opens the menu from `trigger` and clicks the item whose label is `label`.
pub(super) fn click_menu(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    trigger: &'static str,
    label: &str,
) {
    click(window, vcx, trigger);
    let index = act(window, vcx, {
        let label = label.to_string();
        move |app, _, _| {
            app.menu
                .as_ref()
                .and_then(|m| m.items.iter().position(|i| i.label == label))
                .expect("the menu has the item")
        }
    });
    click(window, vcx, MENU_ITEMS[index]);
}

fn focus_url(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, window, cx| {
        app.url.update(cx, |s, cx| s.focus(window, cx));
    });
    frame(window, vcx);
}

fn url_text(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> String {
    act(window, vcx, |app, _, cx| app.url.read(cx).value().to_string())
}

fn autocomplete_open(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, typed: &str) {
    new_http(window, vcx, "Bar");
    env_with_host(window, vcx);
    set_url(window, vcx, typed);
    act(window, vcx, |app, _, cx| app.update_autocomplete(cx));
    frame(window, vcx);
    focus_url(window, vcx);
}

fn selection(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> Option<usize> {
    act(window, vcx, |app, _, _| app.ac.as_ref().map(|a| a.sel))
}

#[gpui::test]
fn the_method_menu_sets_the_request_method(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Verbs");
    click(window, &mut vcx, "method");
    assert!(act(window, &mut vcx, |app, _, _| app.menu.is_some()), "the menu opened");
    click(window, &mut vcx, MENU_ITEMS[1]);
    let method = act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.method.clone()));
    assert_eq!(method.as_deref(), Some("POST"));
}

#[gpui::test]
fn the_send_menu_opens_the_generator_and_the_delay_dialog(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Sender");
    click(window, &mut vcx, "send-menu");
    // Items: Send Now, Send After Delay…, Repeat on Interval…, Generate Client Code, Copy as cURL.
    click(window, &mut vcx, MENU_ITEMS[3]);
    assert!(
        act(window, &mut vcx, |app, _, _| app.modal.is_some()),
        "code generator opens"
    );
    show_modal(window, &mut vcx, None);
    click(window, &mut vcx, "send-menu");
    click(window, &mut vcx, MENU_ITEMS[1]);
    assert!(
        act(window, &mut vcx, |app, _, _| app.modal.is_some()),
        "delay dialog opens"
    );
    show_modal(window, &mut vcx, None);
}

#[gpui::test]
fn the_send_menu_sends_now_and_asks_for_a_repeat_interval(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Sends");
    set_url(window, &mut vcx, &base);
    click_menu(window, &mut vcx, "send-menu", "Send Now");
    wait_for(window, &mut vcx, |app| !app.sending.iter().any(|_| true));
    click_menu(window, &mut vcx, "send-menu", "Repeat on Interval…");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(NameKind::SendRepeat))
    )));
    show_modal(window, &mut vcx, None);
}

#[gpui::test]
fn the_send_menu_copies_curl_and_stops_a_repeat(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Curl");
    set_url(window, &mut vcx, "http://127.0.0.1:1/x");
    click(window, &mut vcx, "send-menu");
    click(window, &mut vcx, MENU_ITEMS[4]);
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone());
    assert!(toast.is_some(), "copying shows a toast");

    act(window, &mut vcx, |app, _, _| app.repeat_secs = Some(30));
    frame(window, &mut vcx);
    click(window, &mut vcx, "send-menu");
    // With a repeat running the menu offers Stop Repeating in place of Repeat on Interval….
    click(window, &mut vcx, MENU_ITEMS[2]);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.repeat_secs), None);
}

#[gpui::test]
fn the_send_button_cancels_an_in_flight_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Slow", ReqProto::Http);
    // A bound listener that never accepts keeps the request in flight.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let base = format!("http://127.0.0.1:{}", silent.local_addr().expect("addr").port());
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    assert!(act(window, &mut vcx, |app, _, _| app.sending.contains(&id)));
    frame(window, &mut vcx);
    click(window, &mut vcx, "send");
    assert!(
        !act(window, &mut vcx, |app, _, _| app.sending.contains(&id)),
        "cancel clears the flight"
    );
}

#[gpui::test]
fn url_autocomplete_moves_with_arrows_and_accepts_with_enter(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    autocomplete_open(window, &mut vcx, "{{ ");
    assert_eq!(selection(window, &mut vcx), Some(0));
    vcx.simulate_keystrokes("down");
    assert_eq!(selection(window, &mut vcx), Some(1));
    vcx.simulate_keystrokes("up");
    assert_eq!(selection(window, &mut vcx), Some(0));
    // Moving up from the first item wraps to the last.
    vcx.simulate_keystrokes("up");
    let last = selection(window, &mut vcx).expect("still open");
    assert!(last > 0, "wrapped to the last item");
    vcx.simulate_keystrokes("down");
    vcx.simulate_keystrokes("enter");
    assert_eq!(selection(window, &mut vcx), None, "accepting closes the list");
    assert!(url_text(window, &mut vcx).contains("_."), "the variable was inserted");
}

#[gpui::test]
fn url_autocomplete_accepts_with_tab_and_closes_with_escape(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    autocomplete_open(window, &mut vcx, "{{ ");
    vcx.simulate_keystrokes("tab");
    assert_eq!(selection(window, &mut vcx), None, "tab accepts");

    set_url(window, &mut vcx, "{{ ");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    frame(window, &mut vcx);
    focus_url(window, &mut vcx);
    vcx.simulate_keystrokes("escape");
    assert_eq!(selection(window, &mut vcx), None, "escape closes");
}

#[gpui::test]
fn url_autocomplete_ignores_other_keys_while_open(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    autocomplete_open(window, &mut vcx, "{{ ");
    vcx.simulate_keystrokes("left");
    assert_eq!(selection(window, &mut vcx), Some(0), "other keys leave the list alone");
}

#[gpui::test]
fn clicking_an_autocomplete_item_accepts_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    autocomplete_open(window, &mut vcx, "{{ ");
    click(window, &mut vcx, AC_ITEMS[1]);
    assert_eq!(selection(window, &mut vcx), None, "the click accepted the item");
    assert!(url_text(window, &mut vcx).contains("_."));
}
