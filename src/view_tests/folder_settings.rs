//! The folder settings dialog: headers, auth and scripts that the requests in a folder inherit.
use super::request_view::click;
use super::sending_paths::new_request;
use super::*;
use crate::app::{MenuAction, Modal};
use crate::model::{AuthKind, ReqProto};
use gpui::Entity;
use gpui_component::input::EditorState;

/// Put text into one of the dialog's editors.
fn fill(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    pick: fn(&Rustomnia) -> Entity<EditorState>,
    text: &str,
) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        pick(app).update(cx, |e, cx| e.set_value(text, window, cx));
    });
}

#[gpui::test]
fn folder_settings_save_headers_auth_and_scripts_and_are_reopened_with_them(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Team", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Admin", None, cx));
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.first())
            .map(|i| i.id.clone())
            .expect("the folder exists")
    });
    act(window, &mut vcx, {
        let folder = folder.clone();
        move |app, window, cx| app.run_action(MenuAction::FolderSettings(folder), window, cx)
    });
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::FolderSettings(_))
    ));

    // Each auth choice is a button that picks its kind.
    click(window, &mut vcx, "fs-auth-1");
    assert_eq!(act(window, &mut vcx, |app, _, _| app.folder_auth_kind), AuthKind::Basic);
    click(window, &mut vcx, "fs-auth-0");
    assert_eq!(act(window, &mut vcx, |app, _, _| app.folder_auth_kind), AuthKind::None);

    fill(
        window,
        &mut vcx,
        |a| a.folder_headers.clone(),
        "X-Team: core\nno colon here\n\n",
    );
    fill(window, &mut vcx, |a| a.folder_pre.clone(), "pre();");
    fill(window, &mut vcx, |a| a.folder_post.clone(), "post();");
    act(window, &mut vcx, |app, window, cx| {
        app.folder_auth_kind = AuthKind::Bearer;
        app.folder_auth_b
            .update(cx, |e, cx| e.set_value("tok".to_string(), window, cx));
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "fs-save");

    let saved = act(window, &mut vcx, {
        let folder = folder.clone();
        move |app, _, _| {
            app.ws()
                .map(|w| w.folder_settings(&folder))
                .expect("the workspace is open")
        }
    });
    let headers: Vec<(String, String)> = saved
        .headers
        .iter()
        .map(|h| (h.name.clone(), h.value.clone()))
        .collect();
    assert_eq!(
        headers,
        vec![
            ("X-Team".into(), "core".into()),
            ("no colon here".into(), String::new())
        ]
    );
    assert_eq!(
        (saved.pre_script.as_str(), saved.post_script.as_str()),
        ("pre();", "post();")
    );
    assert_eq!(
        (saved.auth.kind, saved.auth.b.as_str(), saved.auth.c.as_str()),
        (AuthKind::Bearer, "tok", "Bearer")
    );

    // Reopening shows what was saved.
    act(window, &mut vcx, {
        let folder = folder.clone();
        move |app, window, cx| app.run_action(MenuAction::FolderSettings(folder), window, cx)
    });
    let shown = act(window, &mut vcx, |app, _, cx| {
        (
            app.folder_headers.read(cx).value().to_string(),
            app.folder_auth_kind,
            app.folder_auth_b.read(cx).value().to_string(),
        )
    });
    assert_eq!(
        shown,
        ("X-Team: core\nno colon here".into(), AuthKind::Bearer, "tok".into())
    );

    // Saving an empty dialog removes the folder's settings.
    fill(window, &mut vcx, |a| a.folder_headers.clone(), "");
    fill(window, &mut vcx, |a| a.folder_pre.clone(), "");
    fill(window, &mut vcx, |a| a.folder_post.clone(), "");
    act(window, &mut vcx, |app, _, _| app.folder_auth_kind = AuthKind::None);
    frame(window, &mut vcx);
    click(window, &mut vcx, "fs-save");
    assert!(act(window, &mut vcx, {
        let folder = folder.clone();
        move |app, _, _| !app.ws().expect("open").folders.contains_key(&folder)
    }));
}

#[gpui::test]
fn a_request_in_a_folder_is_sent_with_its_folder_settings(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Team", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Admin", None, cx));
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.first())
            .map(|i| i.id.clone())
            .expect("folder")
    });
    let req = new_request(window, &mut vcx, "Inside", ReqProto::Http);
    act(window, &mut vcx, {
        let (folder, req) = (folder.clone(), req.clone());
        move |app, _, _| {
            app.with_ws(|w| {
                w.items.iter_mut().find(|i| i.id == req).expect("request").parent = Some(folder.clone());
                w.folders.insert(
                    folder.clone(),
                    crate::model::FolderSettings {
                        headers: vec![crate::model::Pair::new("X-Folder", "yes")],
                        ..Default::default()
                    },
                );
            });
        }
    });
    let sent = act(window, &mut vcx, {
        let req = req.clone();
        move |app, _, _| {
            app.ws()
                .and_then(|w| w.effective_request(&req))
                .expect("request")
                .headers
        }
    });
    assert!(sent.iter().any(|h| h.name == "X-Folder" && h.value == "yes"));
}

#[gpui::test]
fn a_folder_can_use_basic_auth(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Basic", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Ops", None, cx));
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| w.items.first()).map(|i| i.id.clone())
    })
    .expect("the folder exists");
    act(window, &mut vcx, {
        let folder = folder.clone();
        move |app, window, cx| app.run_action(MenuAction::FolderSettings(folder), window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.folder_auth_kind = AuthKind::Basic;
        app.folder_auth_a
            .update(cx, |e, cx| e.set_value("ann".to_string(), window, cx));
        app.folder_auth_b
            .update(cx, |e, cx| e.set_value("pw".to_string(), window, cx));
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "fs-save");
    let auth = act(window, &mut vcx, move |app, _, _| {
        app.ws().map(|w| w.folder_settings(&folder).auth)
    })
    .expect("saved");
    assert_eq!(
        (auth.kind, auth.a.as_str(), auth.b.as_str()),
        (AuthKind::Basic, "ann", "pw")
    );
}
