//! Scripts that change the environment, and response tags in a request sent from the UI.

use super::request_view::click;
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::app::{MenuAction, NameKind};
use crate::model::{Environment, ReqProto};

fn set_pre_script(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, script: &str) {
    let script = script.to_string();
    act(window, vcx, move |app, window, cx| {
        app.pre_script.update(cx, |s, cx| s.set_value(script, window, cx));
    });
}

fn env_data(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str) -> String {
    let id = id.to_string();
    act(window, vcx, move |app, _, _| {
        app.ws()
            .and_then(|w| w.environments.iter().find(|e| e.id == id).map(|e| e.data.clone()))
            .unwrap_or_default()
    })
}

#[gpui::test]
fn environment_changes_from_a_pre_request_script_go_to_the_active_environment(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Scripted env", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        w.environments.push(Environment {
            id: "env_dev".into(),
            name: "Dev".into(),
            data: "{\"keep\": 1}".into(),
            color: 0,
            private: false,
            parent: None,
        });
        w.active_env = Some("env_dev".into());
    });
    set_pre_script(
        window,
        &mut vcx,
        "insomnia.environment.set('from_pre', 'set'); insomnia.environment.unset('keep');",
    );
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");

    let data = env_data(window, &mut vcx, "env_dev");
    assert!(data.contains("from_pre") && !data.contains("keep"), "{data}");
}

#[gpui::test]
fn environment_changes_without_an_active_environment_go_to_the_base(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Base env", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        w.base_env = "{\"gone\": 1}".into();
        w.active_env = None;
    });
    set_pre_script(
        window,
        &mut vcx,
        "insomnia.environment.set('added', 'yes'); insomnia.environment.unset('gone');",
    );
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");

    let base_env = act(window, &mut vcx, |app, _, _| {
        app.ws().map(|w| w.base_env.clone()).unwrap_or_default()
    });
    assert!(base_env.contains("added") && !base_env.contains("gone"), "{base_env}");
}

#[gpui::test]
fn a_response_tag_in_the_url_is_filled_from_the_earlier_response(cx: &mut TestAppContext) {
    let first = serve(vec![ok_reply(r#"{"tok": "abc"}"#)]);
    let second = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let a = new_request(window, &mut vcx, "First", ReqProto::Http);
    set_url(window, &mut vcx, &first);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &a).expect("first response");

    let b = new_request(window, &mut vcx, "Second", ReqProto::Http);
    set_url(
        window,
        &mut vcx,
        &format!("{second}/{{% response 'body', '{a}', '$.tok' %}}"),
    );
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &b).expect("second response");
    assert!(
        res.timeline.iter().any(|(_, m)| m.contains("/abc")),
        "the tag resolved to the stored token: {:?}",
        res.timeline
    );
}

fn add_environment(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, id: &str, name: &str) {
    let (id, name) = (id.to_string(), name.to_string());
    act(window, vcx, move |app, _, _| {
        app.ws_mut().expect("workspace").environments.push(Environment {
            id: id.clone(),
            name: name.clone(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        });
    });
}

#[gpui::test]
fn the_environment_manager_selects_renames_and_deletes_environments(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Manager", window, cx)
    });
    add_environment(window, &mut vcx, "env_stage", "Staging");
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    frame(window, &mut vcx);

    click(window, &mut vcx, "env-sub-env_stage");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.env_sel.clone()).as_deref(),
        Some("env_stage")
    );

    click(window, &mut vcx, "env-rename");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(NameKind::RenameEnv(ref id))) if id == "env_stage"
    )));
    show_modal(window, &mut vcx, Some(Modal::Env));

    click(window, &mut vcx, "env-new");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(NameKind::NewEnv))
    )));
    show_modal(window, &mut vcx, Some(Modal::Env));

    click(window, &mut vcx, "env-delete");
    frame(window, &mut vcx);
    let remaining = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .expect("ws")
            .environments
            .iter()
            .map(|e| e.id.clone())
            .collect::<Vec<_>>()
    });
    assert!(!remaining.iter().any(|id| id == "env_stage"), "{remaining:?}");
}

#[gpui::test]
fn menu_actions_select_duplicate_and_remove_environments_and_workspaces(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Source", window, cx)
    });
    add_environment(window, &mut vcx, "env_live", "Live");
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::SelectEnv(Some("env_live".into())), w, cx)
    });
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app
            .ws()
            .and_then(|w| w.active_env.clone()))
        .as_deref(),
        Some("env_live")
    );
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::SelectEnv(None), w, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .expect("ws")
        .active_env
        .is_none()));

    // Deleting the active environment clears the selection too.
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::SelectEnv(Some("env_live".into())), w, cx)
    });
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::DeleteEnv("env_live".into()), w, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| {
        let w = app.ws().expect("ws");
        w.active_env.is_none() && w.environments.iter().all(|e| e.id != "env_live")
    }));

    let source = act(window, &mut vcx, |app, _, _| app.data.workspaces[0].id.clone());
    act(window, &mut vcx, move |app, w, cx| {
        app.run_action(MenuAction::WsDuplicate(source), w, cx)
    });
    let names = act(window, &mut vcx, |app, _, _| {
        app.data.workspaces.iter().map(|w| w.name.clone()).collect::<Vec<_>>()
    });
    assert_eq!(names[0], "Source (Copy)", "{names:?}");
    assert!(names.iter().any(|n| n == "Source"), "{names:?}");
}

#[gpui::test]
fn new_requests_of_every_protocol_open_the_name_dialog_with_their_default_name(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    for (proto, default) in [
        (ReqProto::Http, "New Request"),
        (ReqProto::Ws, "New WebSocket Request"),
        (ReqProto::Grpc, "New gRPC Request"),
    ] {
        act(window, &mut vcx, move |app, w, cx| {
            app.run_action(MenuAction::NewRequestIn(None, proto), w, cx)
        });
        frame(window, &mut vcx);
        let shown = act(window, &mut vcx, |app, _, cx| {
            app.modal_input.read(cx).value().to_string()
        });
        assert_eq!(shown, default);
        show_modal(window, &mut vcx, None);
    }
}

#[gpui::test]
fn the_environment_manager_forgets_an_active_environment_that_no_longer_exists(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Gone", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("ws").active_env = Some("env_gone".into())
    });
    act(window, &mut vcx, |app, w, cx| app.open_env_modal(w, cx));
    assert!(act(window, &mut vcx, |app, _, _| app.env_sel.is_none()));
}

#[gpui::test]
fn a_delay_dialog_with_seconds_schedules_the_send(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Delayed", ReqProto::Http);
    act(window, &mut vcx, |app, w, cx| {
        app.open_name_modal(NameKind::SendDelay, "1", w, cx)
    });
    act(window, &mut vcx, |app, w, cx| app.confirm_modal(w, cx));
    assert!(act(window, &mut vcx, |app, _, _| app.modal.is_none()));
}

#[gpui::test]
fn without_a_workspace_no_environment_values_are_known(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.cur_ws = None);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.env_value()),
        serde_json::json!({})
    );
}

#[gpui::test]
fn the_environment_manager_sets_a_colour_and_privacy_for_a_sub_environment(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Envs", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").environments.push(Environment {
            id: "env_stage".into(),
            name: "Stage".into(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        });
    });
    act(window, &mut vcx, |app, window, cx| {
        app.modal = Some(Modal::Env);
        app.env_sel = Some("env_stage".into());
        app.sync_env_editor(window, cx);
    });
    frame(window, &mut vcx);

    click(window, &mut vcx, "env-private");
    let (private, color) = act(window, &mut vcx, |app, _, _| {
        let e = app.ws().expect("workspace").environments[0].clone();
        (e.private, e.color)
    });
    assert!(private && color == 0);

    click(window, &mut vcx, "env-color-4");
    let (private, color) = act(window, &mut vcx, |app, _, _| {
        let e = app.ws().expect("workspace").environments[0].clone();
        (e.private, e.color)
    });
    assert_eq!(color, crate::model::ENV_COLORS[4]);
    assert!(private, "choosing a colour keeps the privacy setting");
}
