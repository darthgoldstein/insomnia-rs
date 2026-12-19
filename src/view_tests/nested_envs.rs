//! Nested sub-environments and folder environments, chosen and used from the UI: the Nested-in menu, the
//! loop refusal, a folder environment changing what a request sends, and secrets masked in the sent body.

use super::request_view::{click, click_menu};
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::app::MenuAction;
use crate::model::{Environment, Item, ItemKind, ReqProto};

fn env(id: &str, parent: Option<&str>, data: &str) -> Environment {
    Environment {
        id: id.into(),
        name: id.into(),
        data: data.into(),
        color: 0,
        private: false,
        parent: parent.map(String::from),
    }
}

#[gpui::test]
fn the_nested_in_menu_sets_a_parent_and_offers_no_loop(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Envs", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        w.environments.push(env("env_outer", None, "{}"));
        w.environments.push(env("env_inner", None, "{}"));
        app.modal = Some(crate::app::Modal::Env);
        app.env_sel = Some("env_inner".into());
    });
    frame(window, &mut vcx);
    // Items: Base Environment, then the other environment (inner is excluded from its own list).
    click_menu(window, &mut vcx, "env-parent", "env_outer");
    let parent = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| {
            w.environments
                .iter()
                .find(|e| e.id == "env_inner")
                .and_then(|e| e.parent.clone())
        })
    });
    assert_eq!(parent.as_deref(), Some("env_outer"));

    // Making the outer environment a child of the inner one would be a loop: refused, nothing changes.
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(
            MenuAction::SetEnvParent("env_outer".into(), Some("env_inner".into())),
            w,
            cx,
        )
    });
    let outer = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| {
            w.environments
                .iter()
                .find(|e| e.id == "env_outer")
                .and_then(|e| e.parent.clone())
        })
    });
    assert_eq!(outer, None);
}

#[gpui::test]
fn deleting_a_parent_environment_leaves_its_children_under_the_base(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Envs", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        w.environments.push(env("env_p", None, "{}"));
        w.environments.push(env("env_c", Some("env_p"), "{}"));
    });
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::DeleteEnv("env_p".into()), w, cx)
    });
    let parent = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| {
            w.environments
                .iter()
                .find(|e| e.id == "env_c")
                .and_then(|e| e.parent.clone())
        })
    });
    assert_eq!(parent, None);
}

#[gpui::test]
fn a_folder_environment_changes_the_url_of_the_requests_inside_it(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Inside", ReqProto::Http);
    set_url(window, &mut vcx, &format!("{base}/{{{{ _.path }}}}"));
    act(window, &mut vcx, |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        w.base_env = r#"{"path":"from-base"}"#.into();
        w.items.push(Item {
            id: "fld_env".into(),
            parent: None,
            name: "Folder".into(),
            expanded: true,
            kind: ItemKind::Folder,
        });
        for it in &mut w.items {
            if it.id != "fld_env" {
                it.parent = Some("fld_env".into());
            }
        }
        w.folders.insert(
            "fld_env".into(),
            crate::model::FolderSettings {
                environment: r#"{"path":"from-folder"}"#.into(),
                ..Default::default()
            },
        );
    });
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &id).expect("response");
    assert!(res.url.ends_with("/from-folder"), "{}", res.url);
}

#[gpui::test]
fn a_folder_environment_that_is_not_a_json_object_is_refused(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Envs", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").items.push(Item {
            id: "fld_bad".into(),
            parent: None,
            name: "Bad".into(),
            expanded: true,
            kind: ItemKind::Folder,
        });
    });
    act(window, &mut vcx, |app, window, cx| {
        app.open_folder_settings("fld_bad", window, cx)
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.folder_env.update(cx, |e, cx| e.set_value("[1, 2]", window, cx));
    });
    act(window, &mut vcx, |app, _, cx| app.save_folder_settings(cx));
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone());
    assert_eq!(toast.as_deref(), Some("The folder environment must be a JSON object"));
    let saved = act(window, &mut vcx, |app, _, _| {
        app.ws().map(|w| w.folder_settings("fld_bad").environment)
    });
    assert_eq!(saved.as_deref(), Some(""));
}

#[gpui::test]
fn secret_variables_are_masked_in_the_sent_body_the_console_shows(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Masked", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| {
            r.method = "POST".into();
            r.body_kind = crate::model::BodyKind::Json;
        })
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").base_env = r#"{"apiToken":"tok-very-secret"}"#.into();
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.body
            .update(cx, |s, cx| s.set_value(r#"{"auth":"{{ _.apiToken }}"}"#, window, cx));
    });
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &id).expect("response");
    let sent = String::from_utf8_lossy(&res.sent_body).into_owned();
    assert!(!sent.contains("tok-very-secret"), "{sent}");
    assert!(sent.contains("••••"), "{sent}");
}
