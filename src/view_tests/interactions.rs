//! Interaction tests: keyboard and pointer flows driven through the real root view.

use super::*;
use crate::app::{MenuAction, MenuItemDef, NameKind, ReqTab};

#[gpui::test]
fn menu_opens_and_running_an_action_closes_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let items = vec![MenuItemDef::new("Expand all folders", MenuAction::ExpandAll)];
    act(window, &mut vcx, |app, _, cx| {
        app.open_menu(gpui::point(gpui::px(10.), gpui::px(10.)), items, 120.0, cx)
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.menu.is_some()));

    act(window, &mut vcx, |app, window, cx| {
        app.run_action(MenuAction::ExpandAll, window, cx)
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.menu.is_none()));
}

#[gpui::test]
fn rename_request_through_the_name_dialog(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Renames", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Before", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let id = act(window, &mut vcx, |app, _, _| app.active_id().unwrap_or_default());

    act(window, &mut vcx, |app, window, cx| {
        app.open_name_modal(NameKind::RenameItem(id.clone()), "Before", window, cx)
    });
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Name(NameKind::RenameItem(_)))
    ));

    act(window, &mut vcx, |app, window, cx| {
        app.modal_input
            .update(cx, |s, cx| s.set_value("After".to_string(), window, cx));
    });
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);

    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
    let name = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.iter().find(|i| i.id == id).map(|i| i.name.clone()))
    });
    assert_eq!(name.as_deref(), Some("After"));
}

#[gpui::test]
fn empty_rename_is_refused_and_keeps_the_dialog_open(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.open_name_modal(NameKind::NewWorkspace, "", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_some()));
}

#[gpui::test]
fn request_tabs_switch_the_visible_pane(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Tabs", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Tabbed", None, ReqProto::Http, window, cx)
    });
    for tab in [
        ReqTab::Auth,
        ReqTab::Query,
        ReqTab::Headers,
        ReqTab::Scripts,
        ReqTab::Body,
    ] {
        act(window, &mut vcx, |app, _, _| app.req_tab = tab);
        frame(window, &mut vcx);
        let current = act(window, &mut vcx, |app, _, _| app.req_tab);
        assert_eq!(current, tab);
    }
}

#[gpui::test]
fn autocomplete_offers_matching_variables_and_accepts_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Autocomplete", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").base_env = r#"{"host": "api.test", "token": "t"}"#.to_string();
    });
    act(window, &mut vcx, |app, window, cx| {
        app.url.update(cx, |s, cx| s.set_value("https://{{ ho", window, cx));
    });
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    frame(window, &mut vcx);

    let items = act(window, &mut vcx, |app, _, _| {
        app.ac.as_ref().map(|a| a.items.clone()).unwrap_or_default()
    });
    assert!(items.iter().any(|i| i.ends_with("host")), "offers host, got {items:?}");

    act(window, &mut vcx, |app, window, cx| {
        let idx = app
            .ac
            .as_ref()
            .and_then(|a| a.items.iter().position(|i| i.ends_with("host")))
            .unwrap_or(0);
        app.accept_autocomplete(idx, window, cx)
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_none()));
    let text = act(window, &mut vcx, |app, _, cx| app.url.read(cx).value().to_string());
    assert!(text.contains("host"), "inserted variable, got {text}");
}

#[gpui::test]
fn import_refuses_unknown_text_and_keeps_the_dialog(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let before = act(window, &mut vcx, |app, _, _| app.data.workspaces.len());
    act(window, &mut vcx, |app, window, cx| {
        app.modal = Some(Modal::Import);
        app.modal_editor
            .update(cx, |s, cx| s.set_value("this is not a collection", window, cx));
        app.confirm_modal(window, cx);
    });
    frame(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.data.workspaces.len()), before);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Import)
    ));
    assert_eq!(
        act(window, &mut vcx, |app, _, cx| app
            .modal_editor
            .read(cx)
            .value()
            .to_string()),
        "this is not a collection",
        "the text stays to be fixed"
    );
}

#[gpui::test]
fn import_a_curl_command_adds_and_opens_a_collection(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let before = act(window, &mut vcx, |app, _, _| app.data.workspaces.len());
    act(window, &mut vcx, |app, window, cx| {
        app.modal = Some(Modal::Import);
        app.modal_editor
            .update(cx, |s, cx| s.set_value("curl https://imported.test/items", window, cx));
        app.confirm_modal(window, cx);
    });
    frame(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.data.workspaces.len()), before + 1);
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_some()));
    assert!(
        act(window, &mut vcx, |app, _, cx| app
            .modal_editor
            .read(cx)
            .value()
            .is_empty()),
        "the imported text is not kept"
    );
}

#[gpui::test]
fn environment_manager_creates_renames_and_edits_an_environment(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Envs", window, cx)
    });
    frame(window, &mut vcx);

    // open the manager: the base environment is selected and shown
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Env)
    ));
    assert!(act(window, &mut vcx, |app, _, _| app.env_sel.is_none()));

    // create a named environment from the manager's name dialog
    act(window, &mut vcx, |app, window, cx| {
        app.open_name_modal(NameKind::NewEnv, "Staging", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);
    let (count, sel) = act(window, &mut vcx, |app, _, _| {
        (app.ws().map(|w| w.environments.len()).unwrap_or(0), app.env_sel.clone())
    });
    assert_eq!(count, 1);
    let staging = sel.expect("new environment is selected");
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Env)
    ));

    // edit its JSON: valid text is saved, invalid text is flagged
    act(window, &mut vcx, |app, window, cx| {
        app.modal_editor.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        })
    });
    vcx.simulate_input("{\"host\": \"staging.test\"}");
    frame(window, &mut vcx);
    let saved = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.environments.iter().find(|e| e.id == staging).map(|e| e.data.clone()))
    });
    assert!(saved.is_some_and(|d| d.contains("staging.test")));

    act(window, &mut vcx, |app, window, cx| {
        app.modal_editor.update(cx, |s, cx| s.set_value("", window, cx))
    });
    vcx.simulate_input("{\"host\": ");
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.env_error.is_some()));

    // rename from the manager and return to it when the dialog closes
    act(window, &mut vcx, |app, window, cx| {
        app.open_name_modal(NameKind::RenameEnv(staging.clone()), "Staging", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.close_modal(cx));
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Env)
    ));
}

/// Id of the item named `name` in the active workspace.
fn item_id(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, name: &'static str) -> String {
    act(window, vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.iter().find(|i| i.name == name).map(|i| i.id.clone()))
            .expect("item exists")
    })
}

/// Parent id (None at the root) and position in the item list of the named item.
fn placement(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    name: &'static str,
) -> (Option<String>, usize) {
    act(window, vcx, |app, _, _| {
        let w = app.ws().expect("workspace");
        let pos = w.items.iter().position(|i| i.name == name).expect("item exists");
        (w.items[pos].parent.clone(), pos)
    })
}

#[gpui::test]
fn dropping_a_request_on_a_folder_moves_it_inside_and_expands_the_folder(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Dnd folder", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Folder", None, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Dropped", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let folder = item_id(window, &mut vcx, "Folder");
    let dragged = item_id(window, &mut vcx, "Dropped");

    // the sidebar row's drop handler
    act(window, &mut vcx, |app, window, cx| {
        app.move_item(&dragged, &folder, window, cx)
    });
    frame(window, &mut vcx);

    assert_eq!(placement(window, &mut vcx, "Dropped").0, Some(folder.clone()));
    let expanded = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| w.item(&folder).map(|f| f.expanded))
    });
    assert_eq!(expanded, Some(true));
}

#[gpui::test]
fn dropping_a_request_on_another_request_places_it_before_that_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Dnd order", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("First", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Second", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let target = item_id(window, &mut vcx, "First");
    let dragged = item_id(window, &mut vcx, "Second");

    act(window, &mut vcx, |app, window, cx| {
        app.move_item(&dragged, &target, window, cx)
    });
    frame(window, &mut vcx);

    let (parent_second, pos_second) = placement(window, &mut vcx, "Second");
    let (parent_first, pos_first) = placement(window, &mut vcx, "First");
    assert_eq!(parent_second, parent_first, "lands beside the target");
    assert!(pos_second < pos_first, "lands before the target");
}

#[gpui::test]
fn dropping_an_item_on_itself_changes_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Dnd self", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Solo", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let id = item_id(window, &mut vcx, "Solo");
    let before = placement(window, &mut vcx, "Solo");

    act(window, &mut vcx, |app, window, cx| app.move_item(&id, &id, window, cx));
    frame(window, &mut vcx);

    assert_eq!(placement(window, &mut vcx, "Solo"), before);
}

#[gpui::test]
fn a_folder_cannot_be_dropped_into_its_own_subfolder(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Dnd cycle", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Outer", None, cx));
    let outer = item_id(window, &mut vcx, "Outer");
    act(window, &mut vcx, |app, _, cx| {
        app.create_folder("Inner", Some(outer.clone()), cx)
    });
    frame(window, &mut vcx);
    let inner = item_id(window, &mut vcx, "Inner");

    act(window, &mut vcx, |app, window, cx| {
        app.move_item(&outer, &inner, window, cx)
    });
    frame(window, &mut vcx);

    assert_eq!(placement(window, &mut vcx, "Outer").0, None, "outer stays at the root");
    assert_eq!(placement(window, &mut vcx, "Inner").0, Some(outer));
}

#[gpui::test]
fn dropping_on_the_tree_background_moves_an_item_to_the_root(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Dnd root", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Parent", None, cx));
    let folder = item_id(window, &mut vcx, "Parent");
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Nested", Some(folder.clone()), ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let nested = item_id(window, &mut vcx, "Nested");

    act(window, &mut vcx, |app, _, cx| app.move_item_to_root(&nested, cx));
    frame(window, &mut vcx);

    assert_eq!(placement(window, &mut vcx, "Nested").0, None);
}

/// Debug selectors of the sidebar rows, by visible index (see `sidebar_row`).
const ROW_SELECTORS: [&str; 12] = [
    "sidebar-row-0",
    "sidebar-row-1",
    "sidebar-row-2",
    "sidebar-row-3",
    "sidebar-row-4",
    "sidebar-row-5",
    "sidebar-row-6",
    "sidebar-row-7",
    "sidebar-row-8",
    "sidebar-row-9",
    "sidebar-row-10",
    "sidebar-row-11",
];

/// Centre of the sidebar row showing the named item, from the last rendered frame.
fn row_centre(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    name: &'static str,
) -> gpui::Point<gpui::Pixels> {
    let index = act(window, vcx, |app, _, _| {
        let w = app.ws().expect("workspace");
        w.visible("")
            .iter()
            .position(|(idx, _)| w.items[*idx].name == name)
            .expect("row is visible")
    });
    let bounds = vcx.debug_bounds(ROW_SELECTORS[index]).expect("the row is rendered");
    bounds.center()
}

#[gpui::test]
fn dragging_a_request_with_the_pointer_onto_a_folder_row_moves_it(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, px};
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Pointer dnd", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| {
        app.create_folder("Destination", None, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Carried", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let folder = item_id(window, &mut vcx, "Destination");

    let start = row_centre(window, &mut vcx, "Carried");
    let end = row_centre(window, &mut vcx, "Destination");

    // press on the request row, drag past the threshold, release over the folder row
    vcx.simulate_mouse_move(start, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    vcx.simulate_mouse_move(
        start + gpui::point(px(0.), px(6.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    vcx.run_until_parked();
    vcx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    vcx.run_until_parked();
    vcx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    frame(window, &mut vcx);

    assert_eq!(placement(window, &mut vcx, "Carried").0, Some(folder));
}

/// Names of the sidebar rows the current filter leaves visible, in order.
fn visible_names(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> Vec<String> {
    act(window, vcx, |app, _, cx| {
        let filter = app.filter.read(cx).value().to_string();
        let w = app.ws().expect("workspace");
        w.visible(&filter)
            .iter()
            .map(|(idx, _)| w.items[*idx].name.clone())
            .collect()
    })
}

#[gpui::test]
fn sidebar_filter_narrows_the_rows_and_clearing_it_restores_them(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Filtering", window, cx)
    });
    for name in ["Alpha", "Beta", "Alphabet"] {
        act(window, &mut vcx, |app, window, cx| {
            app.create_request(name, None, ReqProto::Http, window, cx)
        });
    }
    frame(window, &mut vcx);
    assert_eq!(visible_names(window, &mut vcx), ["Alpha", "Beta", "Alphabet"]);

    // type into the filter box as a user would
    act(window, &mut vcx, |app, window, cx| {
        app.filter.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        })
    });
    vcx.simulate_input("alpha");
    frame(window, &mut vcx);
    assert_eq!(visible_names(window, &mut vcx), ["Alpha", "Alphabet"]);
    assert!(vcx.debug_bounds(ROW_SELECTORS[1]).is_some(), "second row is drawn");
    assert!(vcx.debug_bounds(ROW_SELECTORS[2]).is_none(), "third row is not drawn");

    // a filter that matches nothing leaves no rows
    act(window, &mut vcx, |app, window, cx| {
        app.filter.update(cx, |s, cx| s.set_value("zzz", window, cx))
    });
    frame(window, &mut vcx);
    assert!(visible_names(window, &mut vcx).is_empty());
    assert!(vcx.debug_bounds(ROW_SELECTORS[0]).is_none(), "no rows are drawn");

    // clearing the filter brings everything back
    act(window, &mut vcx, |app, window, cx| {
        app.filter.update(cx, |s, cx| s.set_value("", window, cx))
    });
    frame(window, &mut vcx);
    assert_eq!(visible_names(window, &mut vcx), ["Alpha", "Beta", "Alphabet"]);
    assert!(vcx.debug_bounds(ROW_SELECTORS[2]).is_some());
}

#[gpui::test]
fn autocomplete_inserts_correctly_after_multibyte_text(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Multibyte", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").base_env = r#"{"host": "api.test"}"#.to_string();
    });
    // "é" and "🙂" are multi-byte: the caret and the replaced span must be counted in bytes, not characters
    act(window, &mut vcx, |app, window, cx| {
        app.url.update(cx, |s, cx| s.set_value("https://é🙂/{{ ho", window, cx));
    });
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.ac.is_some()),
        "autocomplete is offered"
    );

    act(window, &mut vcx, |app, window, cx| {
        app.accept_autocomplete(0, window, cx)
    });
    frame(window, &mut vcx);
    let text = act(window, &mut vcx, |app, _, cx| app.url.read(cx).value().to_string());
    assert!(
        text.starts_with("https://é🙂/"),
        "the text before the variable is untouched: {text}"
    );
    assert!(
        text.ends_with("{{ _.host }}"),
        "the variable is inserted in place, with the _. prefix: {text}"
    );
    assert_eq!(text.matches("{{").count(), 1, "nothing is duplicated: {text}");
}

#[gpui::test]
fn pasting_a_large_document_imports_it_without_showing_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let before = act(window, &mut vcx, |app, _, _| app.data.workspaces.len());
    let mut doc = String::from("curl https://imported.test/items -H 'X-Pad: ");
    doc.push_str(&"a".repeat(600 * 1024));
    doc.push('\'');
    act(window, &mut vcx, |app, window, cx| {
        app.modal = Some(Modal::Import);
        app.paste_for_import("curl https://small.test/".into(), window, cx);
        assert_eq!(app.modal_editor.read(cx).value().as_ref(), "curl https://small.test/");
        app.paste_for_import(doc, window, cx);
    });
    frame(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.data.workspaces.len()), before + 1);
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
}
