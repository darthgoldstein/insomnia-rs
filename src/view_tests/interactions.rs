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
        if let Some(w) = app.ws_mut() {
            w.base_env = r#"{"host": "api.test", "token": "t"}"#.to_string();
        }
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
