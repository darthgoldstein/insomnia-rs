//! View tests: the real `Insomnia` root rendered in a gpui test window, driven through its state and events.

use crate::app::{Insomnia, Modal, NameKind};
use crate::model::ReqProto;
use gpui::{TestAppContext, VisualTestContext, WindowHandle};

/// Open the app in a test window and render its first frame.
fn open_app(cx: &mut TestAppContext) -> (WindowHandle<Insomnia>, VisualTestContext) {
    cx.update(gpui_component::init);
    let window = cx.add_window(Insomnia::new);
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    frame(window, &mut vcx);
    (window, vcx)
}

/// Re-render the root after a state change.
fn frame(_window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) {
    vcx.update(|window, _| window.refresh());
    vcx.run_until_parked();
}

/// Replace the open modal and render it.
fn show_modal(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, modal: Option<Modal>) {
    let _ = window.update(vcx, |app, _, cx| {
        app.modal = modal;
        cx.notify();
    });
    frame(window, vcx);
}

#[gpui::test]
fn every_modal_renders(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let modals = [
        Modal::Name(NameKind::NewRequest(None, ReqProto::Http)),
        Modal::Env,
        Modal::Cookies,
        Modal::Settings,
        Modal::Import,
        Modal::Text("text body".into()),
        Modal::Code("curl https://example.test".into()),
        Modal::Certs,
        Modal::Mock,
        Modal::Runner,
        Modal::Git,
        Modal::About,
    ];
    for modal in modals {
        show_modal(window, &mut vcx, Some(modal));
    }
    show_modal(window, &mut vcx, None);
}

/// Run `f` against the app inside its window, with the window and context it would receive from gpui.
fn act<R>(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    f: impl FnOnce(&mut Insomnia, &mut gpui::Window, &mut gpui::Context<Insomnia>) -> R,
) -> R {
    window
        .update(vcx, |app, window, cx| f(app, window, cx))
        .expect("window is open")
}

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

/// One-shot loopback HTTP server: answers each request with the next canned response, closing each connection.
fn serve(responses: Vec<String>) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for reply in responses {
            let Ok((mut stream, _)) = listener.accept() else { break };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 1024];
            while let Ok(n) = stream.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    format!("http://{addr}")
}

fn ok_reply(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Render frames until `ready` holds or a few seconds pass; background work finishes on its own threads.
fn wait_for(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    mut ready: impl FnMut(&mut Insomnia) -> bool,
) -> bool {
    for _ in 0..400 {
        // Timers in the app fire on the test clock, so move it forward each time around.
        vcx.executor().advance_clock(std::time::Duration::from_millis(100));
        frame(window, vcx);
        if act(window, vcx, |app, _, _| ready(app)) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

#[gpui::test]
fn sending_showing_and_running_requests(cx: &mut TestAppContext) {
    use crate::model::ReqProto;
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Network", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Get", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let base = serve(vec![
        ok_reply("{\"ok\":true}"),
        ok_reply("{\"ok\":2}"),
        ok_reply("{\"ok\":3}"),
    ]);

    // no URL yet: send reports it instead of sending
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.url
            .update(cx, |s, cx| s.set_value(format!("{base}/hello"), window, cx));
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    assert!(
        wait_for(window, &mut vcx, |app| !app.responses.is_empty()),
        "response arrives"
    );

    act(window, &mut vcx, |app, window, cx| app.show_response(window, cx));
    act(window, &mut vcx, |app, _, _| app.resp_raw = true);
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::PrettifyBody, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::CopyResponse, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::ShowHistory(0), window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::SetPreview(false), window, cx)
    });
    frame(window, &mut vcx);

    // the runner sends every HTTP request in the workspace
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    assert!(wait_for(window, &mut vcx, |app| !app.runner_running), "runner finishes");

    // repeat schedules a long timer; cancelling it covers the stop path
    act(window, &mut vcx, |app, window, cx| app.start_repeat(3600, window, cx));
    act(window, &mut vcx, |app, _, cx| app.cancel_send(cx));
    act(window, &mut vcx, |app, window, cx| app.send_after(3600, window, cx));
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    frame(window, &mut vcx);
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
    for theme in ["studio-light", "one-dark", "gruvbox-dark", "no-such-theme"] {
        act(window, &mut vcx, |app, window, cx| app.set_theme(theme, window, cx));
        frame(window, &mut vcx);
    }
    act(window, &mut vcx, |app, window, cx| app.refresh_theme(window, cx));
    act(window, &mut vcx, |app, _, cx| app.commit(cx));
    frame(window, &mut vcx);
}

/// A response with headers, cookies, a timeline and a JSON body, so every response tab has content.
fn sample_response(url: &str) -> crate::http::Response {
    use crate::http::Response;
    use crate::model::Cookie;
    Response {
        status: 200,
        status_text: "OK".into(),
        headers: vec![
            ("content-type".into(), "application/json".into()),
            ("set-cookie".into(), "sid=1".into()),
        ],
        body: br#"{"items":[{"id":1,"name":"one"},{"id":2,"name":"two"}]}"#.to_vec(),
        elapsed_ms: 12,
        size: 52,
        timeline: vec![
            ('*', "Preparing request".into()),
            ('>', "GET /x HTTP/1.1".into()),
            ('<', "HTTP/1.1 200 OK".into()),
            ('+', "✓ status is 200".into()),
            ('!', "✗ body has a name".into()),
        ],
        cookies: vec![Cookie {
            domain: "a.test".into(),
            path: "/".into(),
            name: "sid".into(),
            value: "1".into(),
        }],
        url: url.into(),
        at: 0,
        error: None,
    }
}

#[gpui::test]
fn every_request_and_response_state_renders(cx: &mut TestAppContext) {
    use crate::app::{ReqTab, RespTab};
    use crate::model::{AuthKind, BodyKind, ReqProto};
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Render", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.create_folder("Group", None, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Plain", None, ReqProto::Http, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Socket", None, ReqProto::Ws, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Proto", None, ReqProto::Grpc, window, cx)
    });
    frame(window, &mut vcx);

    let (ids, folder): (Vec<String>, String) = act(window, &mut vcx, |app, _, _| {
        let w = app.ws().expect("workspace");
        let ids = w
            .items
            .iter()
            .filter(|i| i.req().is_some())
            .map(|i| i.id.clone())
            .collect();
        let folder = w
            .items
            .iter()
            .find(|i| i.req().is_none())
            .map(|i| i.id.clone())
            .unwrap_or_default();
        (ids, folder)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Nested", Some(folder.clone()), ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);

    for id in &ids {
        act(window, &mut vcx, |app, window, cx| {
            app.select_request_force(id, window, cx)
        });
        frame(window, &mut vcx);
        for tab in [
            ReqTab::Body,
            ReqTab::Auth,
            ReqTab::Query,
            ReqTab::Headers,
            ReqTab::Scripts,
            ReqTab::Docs,
            ReqTab::Proto,
        ] {
            act(window, &mut vcx, |app, _, _| app.req_tab = tab);
            frame(window, &mut vcx);
        }
        for body in [
            BodyKind::None,
            BodyKind::Json,
            BodyKind::FormUrlEncoded,
            BodyKind::Multipart,
            BodyKind::Graphql,
            BodyKind::Xml,
            BodyKind::Yaml,
            BodyKind::Text,
        ] {
            act(window, &mut vcx, |app, _, cx| {
                app.mutate_req(cx, move |r| r.body_kind = body)
            });
            act(window, &mut vcx, |app, _, _| app.req_tab = ReqTab::Body);
            frame(window, &mut vcx);
        }
        for auth in AuthKind::ALL {
            act(window, &mut vcx, |app, _, cx| {
                app.mutate_req(cx, move |r| r.auth.kind = auth)
            });
            act(window, &mut vcx, |app, _, _| app.req_tab = ReqTab::Auth);
            frame(window, &mut vcx);
        }
        act(window, &mut vcx, |app, _, cx| {
            app.mutate_req(cx, |r| r.method = "DELETE".into())
        });
        act(window, &mut vcx, |app, _, cx| {
            app.show_desc = true;
            cx.notify();
        });
        frame(window, &mut vcx);
        act(window, &mut vcx, |app, _, _| app.show_desc = false);

        let url = "https://a.test/x".to_string();
        act(window, &mut vcx, |app, _, _| {
            app.responses.insert(id.clone(), sample_response(&url));
            app.history.insert(id.clone(), vec![sample_response(&url)]);
        });
        for tab in [RespTab::Preview, RespTab::Headers, RespTab::Cookies, RespTab::Timeline] {
            for raw in [false, true] {
                act(window, &mut vcx, |app, _, _| {
                    app.resp_tab = tab;
                    app.resp_raw = raw;
                });
                frame(window, &mut vcx);
            }
        }
    }

    act(window, &mut vcx, |app, _, _| app.sidebar_visible = false);
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, _, _| app.sidebar_visible = true);
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| app.go_dashboard(cx));
    frame(window, &mut vcx);
}

#[gpui::test]
fn operating_system_calls_go_through_the_host(cx: &mut TestAppContext) {
    use crate::app::MenuAction;
    use crate::platform::testing::Recorder;
    use std::sync::Arc;

    let (window, mut vcx) = open_app(cx);
    let recorder = Arc::new(Recorder::default());
    act(window, &mut vcx, |app, window, cx| {
        app.host = recorder.clone();
        app.create_workspace("Repo", window, cx);
        app.git_inputs[0].update(cx, |s, cx| s.set_value("/work/repo".to_string(), window, cx));
        app.run_action(MenuAction::PluginsOpen, window, cx);
        app.git_run("pull", window, cx);
    });
    vcx.run_until_parked();
    let calls = recorder.calls();
    assert!(
        calls.iter().any(|c| c.starts_with("open ") && c.contains("plugins")),
        "{calls:?}"
    );
    assert!(
        calls.iter().any(|c| c == "run git pull --ff-only in /work/repo"),
        "{calls:?}"
    );
}
