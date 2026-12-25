//! Name dialogs (what each kind does on confirm), the confirm dialog, the environment manager and its JSON editor.

use super::*;
use crate::app::{MenuAction, Modal, NameKind};

fn type_name(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, text: &str) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        app.modal_input.update(cx, |s, cx| s.set_value(text, window, cx));
    });
}

fn confirm(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, vcx);
}

fn open_name(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, kind: NameKind) {
    act(window, vcx, move |app, window, cx| {
        app.open_name_modal(kind, "", window, cx);
    });
    frame(window, vcx);
}

#[gpui::test]
fn a_seconds_dialog_refuses_what_is_not_a_positive_number(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    for bad in ["abc", "0"] {
        open_name(window, &mut vcx, NameKind::SendDelay);
        type_name(window, &mut vcx, bad);
        confirm(window, &mut vcx);
        assert_eq!(
            act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
            Some("Enter a whole number of seconds"),
            "{bad:?} is refused"
        );
    }
}

#[gpui::test]
fn a_repeat_dialog_starts_a_repeating_send(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    open_name(window, &mut vcx, NameKind::SendRepeat);
    type_name(window, &mut vcx, "30");
    confirm(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.repeat_secs), Some(30));
    act(window, &mut vcx, |app, _, _| app.repeat_secs = None);
}

#[gpui::test]
fn the_workspace_and_folder_dialogs_create_and_rename(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    open_name(window, &mut vcx, NameKind::NewWorkspace);
    type_name(window, &mut vcx, "Made here");
    confirm(window, &mut vcx);
    let names = act(window, &mut vcx, |app, _, _| {
        app.data.workspaces.iter().map(|w| w.name.clone()).collect::<Vec<_>>()
    });
    assert!(names.iter().any(|n| n == "Made here"), "{names:?}");

    let id = act(window, &mut vcx, |app, _, _| app.data.workspaces[0].id.clone());
    open_name(window, &mut vcx, NameKind::RenameWorkspace(id));
    type_name(window, &mut vcx, "Renamed");
    confirm(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.data.workspaces[0].name.clone()),
        "Renamed"
    );

    open_name(window, &mut vcx, NameKind::NewFolder(None));
    type_name(window, &mut vcx, "Folder made");
    confirm(window, &mut vcx);
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws().expect("ws").items.iter().any(|i| i.name == "Folder made")
    });
    assert!(folder, "the folder was created");
}

#[gpui::test]
fn the_rename_item_dialog_renames_a_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Rename", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Before", None, ReqProto::Http, window, cx)
    });
    let id = act(window, &mut vcx, |app, _, _| app.active_id().expect("active"));
    open_name(window, &mut vcx, NameKind::RenameItem(id.clone()));
    type_name(window, &mut vcx, "After");
    confirm(window, &mut vcx);
    let name = act(window, &mut vcx, move |app, _, _| {
        app.ws().expect("ws").item(&id).expect("item").name.clone()
    });
    assert_eq!(name, "After");
}

#[gpui::test]
fn the_environment_dialogs_create_and_rename_environments(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Envs", window, cx)
    });
    open_name(window, &mut vcx, NameKind::NewEnv);
    type_name(window, &mut vcx, "Staging");
    confirm(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| matches!(app.modal, Some(Modal::Env))),
        "returns to the manager"
    );
    let (id, selected) = act(window, &mut vcx, |app, _, _| {
        (app.ws().expect("ws").environments[0].id.clone(), app.env_sel.clone())
    });
    assert_eq!(
        selected.as_deref(),
        Some(id.as_str()),
        "the new environment is selected"
    );

    open_name(window, &mut vcx, NameKind::RenameEnv(id.clone()));
    type_name(window, &mut vcx, "Production");
    confirm(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ws().expect("ws").environments[0]
            .name
            .clone()),
        "Production"
    );
}

#[gpui::test]
fn closing_an_environment_name_dialog_returns_to_the_manager(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    open_name(window, &mut vcx, NameKind::NewEnv);
    act(window, &mut vcx, |app, _, cx| app.close_modal(cx));
    assert!(act(window, &mut vcx, |app, _, _| matches!(app.modal, Some(Modal::Env))));
    open_name(window, &mut vcx, NameKind::NewWorkspace);
    act(window, &mut vcx, |app, _, cx| app.close_modal(cx));
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
}

#[gpui::test]
fn the_confirm_dialog_runs_its_action_and_other_dialogs_just_close(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Jar", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").cookies.push(crate::model::Cookie {
            domain: "d".into(),
            path: "/".into(),
            name: "n".into(),
            value: "v".into(),
        });
        app.modal = Some(Modal::Confirm("Delete?".into(), MenuAction::DeleteCookie(0)));
    });
    confirm(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app
            .ws()
            .is_some_and(|w| w.cookies.is_empty())),
        "the confirmed action ran"
    );

    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::About));
    confirm(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.modal.is_none()),
        "other dialogs close"
    );
}

#[gpui::test]
fn the_environment_editor_keeps_only_valid_json(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Editor", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    frame(window, &mut vcx);
    let before = act(window, &mut vcx, |app, _, _| app.ws().expect("ws").base_env.clone());
    // set_value does not emit a change, so start from an empty editor and type.
    act(window, &mut vcx, |app, window, cx| {
        app.modal_editor
            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.modal_editor.update(cx, |s, cx| s.focus(window, cx));
    });
    frame(window, &mut vcx);
    // The editor closes brackets for you, so use plain text to pass through invalid states.
    vcx.simulate_input("x");
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.env_error.is_some()),
        "invalid JSON is reported"
    );
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ws().expect("ws").base_env.clone()),
        before,
        "nothing saved"
    );

    vcx.simulate_keystrokes("backspace");
    frame(window, &mut vcx);
    vcx.simulate_input("1");
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.env_error.is_none()),
        "valid JSON clears the error"
    );
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ws().expect("ws").base_env.clone()),
        "1"
    );
}
