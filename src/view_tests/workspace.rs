use super::*;

#[gpui::test]
fn workspace_request_and_folder_operations(cx: &mut TestAppContext) {
    use crate::model::{ItemKind, ReqProto};
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Scratch", window, cx)
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("First", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Socket", None, ReqProto::Ws, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Rpc", None, ReqProto::Grpc, window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Folder", None, cx));
    frame(window, &mut vcx);

    let ids: Vec<String> = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .map(|w| w.items.iter().map(|i| i.id.clone()).collect())
            .unwrap_or_default()
    });
    assert!(ids.len() >= 4, "workspace holds the created items");
    let folder = act(window, &mut vcx, |app, _, _| {
        app.ws().and_then(|w| {
            w.items
                .iter()
                .find(|i| matches!(i.kind, ItemKind::Folder))
                .map(|i| i.id.clone())
        })
    })
    .expect("folder exists");

    for id in &ids {
        act(window, &mut vcx, |app, window, cx| app.select_request(id, window, cx));
        act(window, &mut vcx, |app, window, cx| {
            app.select_request_force(id, window, cx)
        });
        act(window, &mut vcx, |app, window, cx| app.close_tab(id, window, cx));
        act(window, &mut vcx, |app, _, cx| app.move_item_to_root(id, cx));
    }
    frame(window, &mut vcx);
    let first = ids[0].clone();
    act(window, &mut vcx, |app, window, cx| {
        app.duplicate_item(&first, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.move_item(&first, &folder, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.generate_code(&first, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.render_code(window, cx));
    act(window, &mut vcx, |app, _, cx| app.copy_curl(&first, cx));
    act(window, &mut vcx, |app, window, cx| {
        let ws = app.cur_ws.clone().unwrap_or_default();
        app.open_workspace(&ws, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.delete_item(&first, window, cx));
    act(window, &mut vcx, |app, _, cx| app.go_dashboard(cx));
    frame(window, &mut vcx);
}

#[gpui::test]
fn every_menu_action_dispatches(cx: &mut TestAppContext) {
    use crate::app::MenuAction as A;
    use crate::model::{AuthKind, BodyKind, ReqProto};
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Menus", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Target", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Socket", None, ReqProto::Ws, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Rpc", None, ReqProto::Grpc, window, cx)
    });
    frame(window, &mut vcx);
    let id = act(window, &mut vcx, |app, _, _| app.active_id().unwrap_or_default());
    let ws_id = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.iter().find(|i| i.name == "Socket").map(|i| i.id.clone()))
            .unwrap_or_default()
    });

    let actions = vec![
        A::SetMethod("POST".into()),
        A::SetBody(BodyKind::Json),
        A::SetAuth(AuthKind::Bearer),
        A::SetApiKeyIn("query".into()),
        A::SetOAuthGrant("password".into()),
        A::SelectEnv(None),
        A::EditEnvs,
        A::ItemRename(id.clone()),
        A::ItemDuplicate(id.clone()),
        A::ItemCopyCurl(id.clone()),
        A::ItemGenerateCode(id.clone()),
        A::GenerateCode,
        A::SetPreview(true),
        A::SaveResponse,
        A::ShowHistory(0),
        A::AddCert,
        A::MockToggle,
        A::PluginsOpen,
        A::PluginsExample,
        A::GrpcLoad,
        A::GrpcPick,
        A::GrpcSelect(0),
        A::GitRun("status"),
        A::MockPort(0),
        A::AddMockRoute,
        A::DeleteMockRoute("missing".into()),
        A::ToggleMockRoute("missing".into()),
        A::DeleteCert("missing".into()),
        A::ToggleCert("missing".into()),
        A::PickFile(0),
        A::SendDelay,
        A::StopRepeat,
        A::ItemToggle(id.clone()),
        A::NewRequestIn(None, ReqProto::Http),
        A::NewFolderIn(None),
        A::WsRename(ws_id.clone()),
        A::WsDuplicate(ws_id.clone()),
        A::WsExport(ws_id.clone()),
        A::WsDelete(ws_id.clone()),
        A::NewWorkspace,
        A::ImportDialog,
        A::ImportClipboard,
        A::PrettifyBody,
        A::CopyResponse,
        A::CopyCurl,
        A::ClearCookies,
        A::DeleteCookie(0),
        A::DeleteEnv("missing".into()),
        A::CollapseAll,
        A::ExpandAll,
    ];
    for action in actions {
        act(window, &mut vcx, |app, window, cx| app.run_action(action, window, cx));
        frame(window, &mut vcx);
    }
}

#[gpui::test]
fn editing_rows_dialogs_and_themes(cx: &mut TestAppContext) {
    use crate::app::{KvKind, MenuAction, NameKind};
    use crate::model::ReqProto;
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Editing", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Edit me", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let id = act(window, &mut vcx, |app, _, _| app.active_id().unwrap_or_default());

    // rows: add, edit through the input, toggle, promote the blank row, remove, clear
    for kind in [KvKind::Params, KvKind::Headers, KvKind::Form] {
        act(window, &mut vcx, |app, window, cx| app.add_row(kind, window, cx));
        act(window, &mut vcx, |app, window, cx| app.toggle_bulk(kind, window, cx));
        act(window, &mut vcx, |app, window, cx| {
            app.bulk_editor
                .update(cx, |s, cx| s.set_value("X-One: 1\nX-Two: 2", window, cx));
        });
        frame(window, &mut vcx);
        act(window, &mut vcx, |app, window, cx| app.toggle_bulk(kind, window, cx));
        act(window, &mut vcx, |app, _, cx| app.toggle_row(kind, 0, cx));
        act(window, &mut vcx, |app, window, cx| {
            app.promote_blank(kind, 0, window, cx)
        });
        act(window, &mut vcx, |app, window, cx| app.remove_row(kind, 0, window, cx));
        act(window, &mut vcx, |app, window, cx| {
            app.delete_all_rows(kind, window, cx)
        });
        frame(window, &mut vcx);
    }

    // URL with a query string imports its parameters; autocomplete offers variables
    act(window, &mut vcx, |app, window, cx| {
        app.url
            .update(cx, |s, cx| s.set_value("https://a.test/x?one=1&two=2", window, cx));
    });
    act(window, &mut vcx, |app, window, cx| {
        app.import_query_from_url(window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.url
            .update(cx, |s, cx| s.set_value("https://a.test/{{ ho", window, cx));
    });
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    act(window, &mut vcx, |app, window, cx| {
        app.accept_autocomplete(0, window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.refresh_url_pills(cx));
    act(window, &mut vcx, |app, window, cx| app.sync_path_rows(window, cx));
    act(window, &mut vcx, |app, window, cx| app.rebuild_row_subs(window, cx));
    frame(window, &mut vcx);

    // name dialog: open, type a name, confirm
    act(window, &mut vcx, |app, window, cx| {
        app.open_name_modal(NameKind::RenameItem(id.clone()), "Old", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.modal_input.update(cx, |s, cx| s.set_value("Renamed", window, cx));
    });
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);

    // confirm dialog for a destructive action, cancelled then accepted
    act(window, &mut vcx, |app, window, cx| {
        app.confirm_action(MenuAction::ItemDelete(id.clone()), window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.close_modal(cx));
    act(window, &mut vcx, |app, window, cx| {
        app.confirm_action(MenuAction::ItemDelete(id.clone()), window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.confirm_modal(window, cx));
    frame(window, &mut vcx);

    // text dialog and the environment modal
    act(window, &mut vcx, |app, window, cx| {
        app.show_text("Title", "Body text", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.close_modal(cx));
    act(window, &mut vcx, |app, window, cx| app.open_env_modal(window, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.modal_editor
            .update(cx, |s, cx| s.set_value("{\"token\": \"abc\"}", window, cx));
    });
    act(window, &mut vcx, |app, window, cx| app.sync_env_editor(window, cx));
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| app.close_modal(cx));

    // dark mode, named themes, and reapplying the current theme
    for dark in [true, false] {
        act(window, &mut vcx, |app, window, cx| app.set_dark(dark, window, cx));
        frame(window, &mut vcx);
    }
    for theme in ["default-light", "one-dark", "gruvbox-dark", "no-such-theme"] {
        act(window, &mut vcx, |app, window, cx| app.set_theme(theme, window, cx));
        frame(window, &mut vcx);
    }
    act(window, &mut vcx, |app, window, cx| app.refresh_theme(window, cx));
    act(window, &mut vcx, |app, _, cx| app.commit(cx));
    frame(window, &mut vcx);
}
