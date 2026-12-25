//! Tree operations from the sidebar: deleting, duplicating and moving items, and opening a request
//! that is already in a tab.

use super::sending_paths::new_request;
use super::*;
use crate::model::{ItemKind, ReqProto};

fn active(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> Option<String> {
    act(window, vcx, |app, _, _| app.ws().and_then(|w| w.active_request.clone()))
}

fn item_parent(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str) -> Option<String> {
    let id = id.to_string();
    act(window, vcx, move |app, _, _| {
        app.ws().and_then(|w| w.item(&id).map(|i| i.parent.clone())).flatten()
    })
}

#[gpui::test]
fn deleting_an_inactive_item_keeps_the_active_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let keep = new_request(window, &mut vcx, "Keep", ReqProto::Http);
    let drop = new_request(window, &mut vcx, "Drop", ReqProto::Http);
    act(window, &mut vcx, {
        let keep = keep.clone();
        move |app, w, cx| {
            app.select_request_force(&keep, w, cx);
            app.delete_item(&drop, w, cx);
        }
    });
    assert_eq!(active(window, &mut vcx).as_deref(), Some(keep.as_str()));
}

#[gpui::test]
fn deleting_the_active_request_clears_the_selection(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Gone", ReqProto::Http);
    act(window, &mut vcx, {
        let id = id.clone();
        move |app, w, cx| app.delete_item(&id, w, cx)
    });
    assert!(active(window, &mut vcx).is_none());
}

#[gpui::test]
fn duplicating_a_folder_copies_it_without_opening_anything(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Folders", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Shelf", None, cx));
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("ws")
            .items
            .iter()
            .find(|i| i.name == "Shelf")
            .map(|i| i.id.clone())
    })
    .expect("folder");
    act(window, &mut vcx, {
        let folder = folder.clone();
        move |app, w, cx| app.duplicate_item(&folder, w, cx)
    });
    let copies = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("ws")
            .items
            .iter()
            .filter(|i| matches!(i.kind, ItemKind::Folder))
            .count()
    });
    assert_eq!(copies, 2);
    assert!(active(window, &mut vcx).is_none(), "a folder is not opened");
}

#[gpui::test]
fn dragging_an_item_onto_a_folder_or_a_sibling_moves_it_there(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Moves", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Box", None, cx));
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("ws")
            .items
            .iter()
            .find(|i| i.name == "Box")
            .map(|i| i.id.clone())
    })
    .expect("folder");
    let req = new_request(window, &mut vcx, "Mover", ReqProto::Http);
    let sibling = new_request(window, &mut vcx, "Sibling", ReqProto::Http);

    act(window, &mut vcx, {
        let (req, folder) = (req.clone(), folder.clone());
        move |app, w, cx| app.move_item(&req, &folder, w, cx)
    });
    assert_eq!(item_parent(window, &mut vcx, &req).as_deref(), Some(folder.as_str()));

    // Dropping onto a request places the item beside it, under the same parent.
    act(window, &mut vcx, {
        let (req, sibling) = (req.clone(), sibling.clone());
        move |app, w, cx| app.move_item(&req, &sibling, w, cx)
    });
    assert_eq!(item_parent(window, &mut vcx, &req), None);

    // Dropping onto itself does nothing.
    act(window, &mut vcx, {
        let req = req.clone();
        move |app, w, cx| app.move_item(&req, &req, w, cx)
    });
    assert_eq!(item_parent(window, &mut vcx, &req), None);

    act(window, &mut vcx, {
        let req = req.clone();
        move |app, _, cx| app.move_item_to_root(&req, cx)
    });
    assert_eq!(item_parent(window, &mut vcx, &req), None);
}

#[gpui::test]
fn opening_a_request_that_is_already_in_a_tab_does_not_add_another(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Once", ReqProto::Http);
    act(window, &mut vcx, {
        let id = id.clone();
        move |app, w, cx| {
            app.select_request_force(&id, w, cx);
            app.select_request_force(&id, w, cx);
        }
    });
    let count = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| app.tabs.iter().filter(|t| **t == id).count()
    });
    assert_eq!(count, 1);
}

#[gpui::test]
fn tree_actions_with_no_workspace_open_leave_nothing_behind(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Kept", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| app.cur_ws = None);
    act(window, &mut vcx, |app, window, cx| {
        app.select_request_force(&id, window, cx);
        app.create_folder("Ghost", None, cx);
        app.delete_item(&id, window, cx);
        app.duplicate_item(&id, window, cx);
        app.move_item(&id, "nowhere", window, cx);
        app.move_item_to_root(&id, cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_none()));
}

#[gpui::test]
fn sending_with_a_folder_selected_sends_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = new_request(window, &mut vcx, "Anchor", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| app.create_folder("Box", None, cx));
    act(window, &mut vcx, |app, window, cx| {
        let fid = app
            .ws()
            .and_then(|w| w.items.iter().find(|i| i.name == "Box").map(|i| i.id.clone()))
            .expect("folder");
        app.ws_mut().expect("workspace").active_request = Some(fid);
        app.send(window, cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.sending.is_empty()));
}
