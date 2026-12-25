//! Dialogs whose target has gone away, and the environment editor with a missing or invalid
//! environment: each one must leave the data alone instead of failing.

use super::inputs::focus_editor;
use super::*;
use crate::app::NameKind;

fn confirm_name_with(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, kind: NameKind) {
    act(window, vcx, move |app, window, cx| {
        app.open_name_modal(kind, "Renamed", window, cx)
    });
    act(window, vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, vcx);
}

#[gpui::test]
fn renaming_something_that_is_gone_changes_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Gone targets", window, cx)
    });
    let before = act(window, &mut vcx, |app, _, _| {
        app.data.workspaces.iter().map(|w| w.name.clone()).collect::<Vec<_>>()
    });
    confirm_name_with(window, &mut vcx, NameKind::RenameWorkspace("ghost".into()));
    confirm_name_with(window, &mut vcx, NameKind::RenameItem("ghost".into()));
    confirm_name_with(window, &mut vcx, NameKind::RenameEnv("ghost".into()));
    let after = act(window, &mut vcx, |app, _, _| {
        app.data.workspaces.iter().map(|w| w.name.clone()).collect::<Vec<_>>()
    });
    assert_eq!(before, after);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .expect("ws")
        .environments
        .is_empty()));
}

#[gpui::test]
fn a_new_environment_needs_an_open_workspace(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.cur_ws = None);
    confirm_name_with(window, &mut vcx, NameKind::NewEnv);
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_none()));
}

#[gpui::test]
fn the_environment_editor_reports_a_saved_environment_that_is_not_valid_json(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Broken env", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("ws").base_env = "{".into()
    });
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    assert!(act(window, &mut vcx, |app, _, _| app.env_error.is_some()));
}

#[gpui::test]
fn typing_in_a_text_dialog_does_not_touch_the_environment(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Text dialog", window, cx)
    });
    let before = act(window, &mut vcx, |app, _, _| app.ws().expect("ws").base_env.clone());
    act(window, &mut vcx, |app, window, cx| {
        app.show_text("Notes", "1", window, cx)
    });
    focus_editor(window, &mut vcx, |app| app.modal_editor.clone());
    vcx.simulate_input("2");
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.ws().expect("ws").base_env.clone()),
        before
    );
}

#[gpui::test]
fn an_environment_that_was_deleted_under_the_editor_is_not_written(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Deleted under", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.env_sel = Some("env_ghost".into());
        app.modal_editor
            .update(cx, |s, cx| s.set_value("1".to_string(), window, cx));
    });
    focus_editor(window, &mut vcx, |app| app.modal_editor.clone());
    vcx.simulate_input("2");
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .expect("ws")
        .environments
        .is_empty()));
}

#[gpui::test]
fn editing_the_environment_without_a_workspace_keeps_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    act(window, &mut vcx, |app, _, _| app.cur_ws = None);
    act(window, &mut vcx, |app, window, cx| {
        app.modal_editor
            .update(cx, |s, cx| s.set_value("1".to_string(), window, cx));
    });
    focus_editor(window, &mut vcx, |app| app.modal_editor.clone());
    vcx.simulate_input("2");
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.ws().is_none()),
        "no workspace is created by editing"
    );
}
