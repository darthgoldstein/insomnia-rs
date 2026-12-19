//! The sidebar: the workspace menu, request and folder rows (click, right-click and the more button), and folder toggles.

use super::request_view::{click, click_menu};
use super::*;
use crate::app::{Modal, NameKind};
use crate::model::ReqProto;
use gpui::{Modifiers, MouseButton};

const ROWS: [&str; 8] = [
    "sidebar-row-0",
    "sidebar-row-1",
    "sidebar-row-2",
    "sidebar-row-3",
    "sidebar-row-4",
    "sidebar-row-5",
    "sidebar-row-6",
    "sidebar-row-7",
];
const MORE: [&str; 8] = [
    "item-more-0",
    "item-more-1",
    "item-more-2",
    "item-more-3",
    "item-more-4",
    "item-more-5",
    "item-more-6",
    "item-more-7",
];
const TOGGLES: [&str; 8] = [
    "toggle-0", "toggle-1", "toggle-2", "toggle-3", "toggle-4", "toggle-5", "toggle-6", "toggle-7",
];

fn modal_is(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    f: impl FnOnce(&Modal) -> bool + Send + 'static,
) -> bool {
    act(window, vcx, move |app, _, _| app.modal.as_ref().is_some_and(f))
}

fn folder_expanded(app: &Insomnia) -> bool {
    app.ws()
        .expect("ws")
        .items
        .iter()
        .find(|i| i.name == "Folder")
        .expect("folder")
        .expanded
}

fn row_of(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, name: &str) -> usize {
    let name = name.to_string();
    act(window, vcx, move |app, _, _| {
        let w = app.ws().expect("workspace");
        w.visible("")
            .iter()
            .position(|(idx, _)| w.items[*idx].name == name)
            .expect("row is visible")
    })
}

fn right_click(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, selector: &'static str) {
    let at = vcx.debug_bounds(selector).expect("row is drawn").center();
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    frame(window, vcx);
}

fn seeded(cx: &mut TestAppContext) -> (WindowHandle<Insomnia>, VisualTestContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Side", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Folder", None, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Alpha", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    (window, vcx)
}

#[gpui::test]
fn the_workspace_menu_creates_imports_renames_and_deletes(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    click_menu(window, &mut vcx, "sb-ws-more", "New HTTP Request");
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::NewRequest(None, _))
    )));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "sb-ws-more", "New Folder");
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::NewFolder(None))
    )));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "sb-ws-more", "Import…");
    assert!(modal_is(window, &mut vcx, |m| matches!(m, Modal::Import)));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "sb-ws-more", "Import from clipboard");
    assert!(
        act(window, &mut vcx, |app, _, _| app.toast.is_some()),
        "empty clipboard is reported"
    );
    click_menu(window, &mut vcx, "sb-ws-more", "Collapse all folders");
    click_menu(window, &mut vcx, "sb-ws-more", "Expand all folders");
    click_menu(window, &mut vcx, "sb-ws-more", "Rename");
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::RenameWorkspace(_))
    )));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "sb-ws-more", "Delete");
    assert!(
        modal_is(window, &mut vcx, |m| matches!(m, Modal::Confirm(..))),
        "delete asks first"
    );
}

#[gpui::test]
fn clicking_rows_selects_requests_and_toggles_folders(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    let folder = row_of(window, &mut vcx, "Folder");
    let request = row_of(window, &mut vcx, "Alpha");
    click(window, &mut vcx, ROWS[request]);
    let active = act(window, &mut vcx, |app, _, _| app.active_id());
    let alpha = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("ws")
            .items
            .iter()
            .find(|i| i.name == "Alpha")
            .map(|i| i.id.clone())
    });
    assert_eq!(active, alpha, "clicking the row selects the request");
    // A folder row toggles its open state.
    let before = act(window, &mut vcx, |app, _, _| folder_expanded(app));
    click(window, &mut vcx, ROWS[folder]);
    let after = act(window, &mut vcx, |app, _, _| folder_expanded(app));
    assert_ne!(before, after, "clicking a folder row toggles it");
    click(window, &mut vcx, TOGGLES[folder]);
    let again = act(window, &mut vcx, |app, _, _| folder_expanded(app));
    assert_eq!(again, before, "the chevron toggles it back");
}

#[gpui::test]
fn right_clicking_and_the_more_button_open_the_item_menu(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    let request = row_of(window, &mut vcx, "Alpha");
    right_click(window, &mut vcx, ROWS[request]);
    assert!(
        act(window, &mut vcx, |app, _, _| app.menu.is_some()),
        "right click opens the menu"
    );
    click_menu_items_rename(window, &mut vcx);
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::RenameItem(_))
    )));
    show_modal(window, &mut vcx, None);

    // The more button is drawn on hover, so move over the row first.
    let at = vcx.debug_bounds(ROWS[request]).expect("row is drawn").center();
    vcx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);
    // The workspace holds a folder and a request, so a duplicate makes three items.
    click_menu(window, &mut vcx, MORE[request], "Duplicate");
    let count = act(window, &mut vcx, |app, _, _| app.ws().expect("ws").items.len());
    assert_eq!(count, 3);
}

fn click_menu_items_rename(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) {
    let index = act(window, vcx, |app, _, _| {
        app.menu
            .as_ref()
            .and_then(|m| m.items.iter().position(|i| i.label == "Rename"))
            .expect("Rename in the item menu")
    });
    click(window, vcx, super::request_view::MENU_ITEMS[index]);
}

#[gpui::test]
fn the_folder_menu_offers_new_requests_and_folders_inside(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    let folder = row_of(window, &mut vcx, "Folder");
    right_click(window, &mut vcx, ROWS[folder]);
    click_menu_items_new_folder(window, &mut vcx);
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::NewFolder(Some(_)))
    )));
}

fn click_menu_items_new_folder(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) {
    let index = act(window, vcx, |app, _, _| {
        app.menu
            .as_ref()
            .and_then(|m| m.items.iter().position(|i| i.label == "New Folder"))
            .expect("New Folder in the folder menu")
    });
    click(window, vcx, super::request_view::MENU_ITEMS[index]);
}

#[gpui::test]
fn the_workspace_menu_exports_and_deletes_after_confirmation(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    click_menu(window, &mut vcx, "sb-ws-more", "Export");
    assert!(
        act(window, &mut vcx, |app, _, _| matches!(app.modal, Some(Modal::Text(_)))),
        "the export text is shown"
    );
    click(window, &mut vcx, "m-copy");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Copied")
    );
    show_modal(window, &mut vcx, None);

    click_menu(window, &mut vcx, "sb-ws-more", "Delete");
    let message = act(window, &mut vcx, |app, _, _| confirm_text(app));
    assert!(message.contains("Side"), "{message}");
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .data
        .workspaces
        .iter()
        .all(|w| w.name != "Side")));
}

#[gpui::test]
fn an_item_is_deleted_only_after_confirming(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    let request = row_of(window, &mut vcx, "Alpha");
    right_click(window, &mut vcx, ROWS[request]);
    click_menu_label(window, &mut vcx, "Delete");
    let message = act(window, &mut vcx, |app, _, _| confirm_text(app));
    assert!(message.starts_with("Delete \"Alpha\""), "{message}");
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .expect("ws")
        .items
        .iter()
        .all(|i| i.name != "Alpha")));
}

#[gpui::test]
fn a_folder_menu_starts_a_websocket_request_inside_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = seeded(cx);
    let folder = row_of(window, &mut vcx, "Folder");
    right_click(window, &mut vcx, ROWS[folder]);
    click_menu_label(window, &mut vcx, "WebSocket Request");
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::NewRequest(Some(_), ReqProto::Ws))
    )));
}

fn click_menu_label(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, label: &str) {
    let index = act(window, vcx, {
        let label = label.to_string();
        move |app, _, _| {
            app.menu
                .as_ref()
                .and_then(|m| m.items.iter().position(|i| i.label == label))
                .expect("the menu has the item")
        }
    });
    click(window, vcx, super::request_view::MENU_ITEMS[index]);
}

#[gpui::test]
fn an_empty_workspace_offers_a_new_request_button(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Empty", window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "empty-new");
    assert!(modal_is(window, &mut vcx, |m| matches!(
        m,
        Modal::Name(NameKind::NewRequest(None, ReqProto::Http))
    )));
}

/// The text of the confirmation dialog that is open, or nothing.
fn confirm_text(app: &Insomnia) -> String {
    app.modal
        .as_ref()
        .and_then(|m| {
            if let Modal::Confirm(t, _) = m {
                Some(t.clone())
            } else {
                None
            }
        })
        .unwrap_or_default()
}
