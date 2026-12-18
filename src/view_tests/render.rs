use super::*;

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
