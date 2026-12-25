//! The window shell: root keyboard actions, header and status buttons, and dragging the sidebar and pane dividers.

use super::request_view::click;
use super::sending_paths::new_request;
use super::*;
use crate::app::{
    CloseOverlay, Drag, DuplicateRequest, FocusUrl, GoDashboard, Modal, NameKind, NewFolder, NewRequest, OpenSettings,
    SendRequest, ToggleSidebar,
};
use crate::model::ReqProto;
use gpui::{Modifiers, MouseButton, point, px};

/// Dispatches an action from the window root, which must hold focus for the action to reach it.
fn dispatch(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, action: impl gpui::Action) {
    act(window, vcx, |app, window, cx| app.focus.focus(window, cx));
    vcx.dispatch_action(action);
    frame(window, vcx);
}

fn modal_is_settings(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> bool {
    act(window, vcx, |app, _, _| matches!(app.modal, Some(Modal::Settings)))
}

#[gpui::test]
fn the_root_actions_drive_the_app(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Shell", window, cx)
    });
    let _ = new_request(window, &mut vcx, "Shell request", ReqProto::Http);

    dispatch(window, &mut vcx, NewRequest);
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(NameKind::NewRequest(..)))
    )));
    dispatch(window, &mut vcx, CloseOverlay);
    assert!(
        act(window, &mut vcx, |app, _, _| app.modal.is_none()),
        "escape-style close dismisses the dialog"
    );

    dispatch(window, &mut vcx, NewFolder);
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(NameKind::NewFolder(_)))
    )));
    dispatch(window, &mut vcx, CloseOverlay);

    dispatch(window, &mut vcx, OpenSettings);
    assert!(modal_is_settings(window, &mut vcx));
    dispatch(window, &mut vcx, CloseOverlay);

    let before = act(window, &mut vcx, |app, _, _| app.sidebar_visible);
    dispatch(window, &mut vcx, ToggleSidebar);
    assert_ne!(act(window, &mut vcx, |app, _, _| app.sidebar_visible), before);

    dispatch(window, &mut vcx, FocusUrl);

    dispatch(window, &mut vcx, DuplicateRequest);
    let count = act(window, &mut vcx, |app, _, _| app.ws().expect("ws").items.len());
    assert_eq!(count, 2, "duplicate added the request copy");

    dispatch(window, &mut vcx, GoDashboard);
    assert!(
        act(window, &mut vcx, |app, _, _| app.cur_ws.is_none()),
        "back to the dashboard"
    );

    dispatch(window, &mut vcx, SendRequest);
}

#[gpui::test]
fn the_header_and_status_buttons_open_their_dialogs(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Header", window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "hdr-prefs");
    assert!(modal_is_settings(window, &mut vcx));
    show_modal(window, &mut vcx, None);
    click(window, &mut vcx, "status-prefs");
    assert!(modal_is_settings(window, &mut vcx));
    show_modal(window, &mut vcx, None);
    click(window, &mut vcx, "status-about");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::About)
    )));
}

#[gpui::test]
fn dragging_the_sidebar_divider_resizes_the_sidebar(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.drag = Some(Drag::Sidebar));
    let end = point(px(420.), px(400.));
    vcx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);
    let width = act(window, &mut vcx, |app, _, _| app.data.settings.sidebar_width);
    assert!((width - 420.0).abs() < 1.0, "sidebar followed the pointer, got {width}");
    vcx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.drag.is_none()),
        "releasing ends the drag"
    );
}

#[gpui::test]
fn dragging_the_pane_divider_sets_the_split_in_either_layout(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    for horizontal in [false, true] {
        act(window, &mut vcx, move |app, _, _| {
            app.data.settings.horizontal_layout = horizontal;
            app.drag = Some(Drag::Pane);
        });
        let at = point(px(700.), px(500.));
        vcx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
        frame(window, &mut vcx);
        let ratio = act(window, &mut vcx, |app, _, _| app.data.settings.pane_ratio);
        assert!((0.15..=0.85).contains(&ratio), "ratio is clamped, got {ratio}");
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        frame(window, &mut vcx);
    }
    // A stale drag with no button held is dropped.
    act(window, &mut vcx, |app, _, _| app.drag = Some(Drag::Pane));
    vcx.simulate_mouse_move(point(px(10.), px(10.)), MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);
}

#[gpui::test]
fn a_move_without_the_button_ends_a_drag_that_was_left_behind(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.drag = Some(Drag::Sidebar));
    vcx.simulate_mouse_move(point(px(300.), px(300.)), None, Modifiers::default());
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.drag.is_none()),
        "a pointer that is not pressed ends the drag"
    );
}

#[gpui::test]
fn new_request_and_folder_do_nothing_without_an_open_workspace(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.cur_ws = None);
    dispatch(window, &mut vcx, NewRequest);
    dispatch(window, &mut vcx, NewFolder);
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
}

#[gpui::test]
fn closing_removes_a_menu_first_and_clicking_outside_a_menu_dismisses_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let open = |window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext| {
        act(window, vcx, |app, _, cx| {
            app.open_menu(
                point(px(120.), px(120.)),
                vec![crate::app::MenuItemDef::new("Noop", crate::app::MenuAction::EditEnvs)],
                160.0,
                cx,
            )
        });
        frame(window, vcx);
    };
    let is_open =
        |window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext| act(window, vcx, |app, _, _| app.menu.is_some());

    open(window, &mut vcx);
    dispatch(window, &mut vcx, CloseOverlay);
    assert!(!is_open(window, &mut vcx), "close removes the menu");

    open(window, &mut vcx);
    vcx.simulate_click(point(px(2.), px(2.)), Modifiers::default());
    frame(window, &mut vcx);
    assert!(!is_open(window, &mut vcx), "a left click outside closes the menu");

    open(window, &mut vcx);
    let corner = point(px(2.), px(2.));
    vcx.simulate_mouse_down(corner, MouseButton::Right, Modifiers::default());
    vcx.simulate_mouse_up(corner, MouseButton::Right, Modifiers::default());
    frame(window, &mut vcx);
    assert!(!is_open(window, &mut vcx), "a right click outside closes the menu");
}
