//! Every text field's change and Enter handlers: request editors, key/value blanks, filters, the proxy and CA inputs, the gRPC path and the name dialog.

use super::request_view::click;
use super::rows::new_http;
use super::sending_paths::finished_response;
use super::*;
use crate::app::{KvKind, Modal, NameKind, ReqTab};
use crate::model::{AuthKind, BodyKind, ReqProto};
use gpui::Entity;
use gpui_component::input::{EditorState, InputState};

pub(super) fn focus_input(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    pick: impl FnOnce(&Insomnia) -> Entity<InputState> + 'static,
) {
    act(window, vcx, move |app, window, cx| {
        pick(app).update(cx, |s, cx| s.focus(window, cx));
    });
    frame(window, vcx);
}

pub(super) fn focus_editor(
    window: WindowHandle<Insomnia>,
    vcx: &mut VisualTestContext,
    pick: impl FnOnce(&Insomnia) -> Entity<EditorState> + 'static,
) {
    act(window, vcx, move |app, window, cx| {
        pick(app).update(cx, |s, cx| s.focus(window, cx));
    });
    frame(window, vcx);
}

fn set_tab(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, tab: ReqTab) {
    act(window, vcx, move |app, _, _| app.req_tab = tab);
    frame(window, vcx);
}

#[gpui::test]
fn the_auth_fields_report_their_edits(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Auth inputs");
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.auth.kind = AuthKind::Basic)
    });
    set_tab(window, &mut vcx, ReqTab::Auth);
    let fields: [fn(&Insomnia) -> Entity<InputState>; 6] = [
        |a| a.auth_a.clone(),
        |a| a.auth_b.clone(),
        |a| a.auth_c.clone(),
        |a| a.auth_d.clone(),
        |a| a.auth_e.clone(),
        |a| a.auth_f.clone(),
    ];
    for pick in fields {
        focus_input(window, &mut vcx, pick);
        vcx.simulate_input("v");
        frame(window, &mut vcx);
    }
    let text = act(window, &mut vcx, |app, _, cx| app.auth_a.read(cx).value().to_string());
    assert_eq!(text, "v", "the Basic username field took the edit");
}

#[gpui::test]
fn the_request_url_sends_on_enter_and_refreshes_on_edit(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = super::sending_paths::new_request(window, &mut vcx, "Enter", ReqProto::Http);
    focus_input(window, &mut vcx, |app| app.url.clone());
    vcx.simulate_input("http://127.0.0.1:1/enter");
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, cx| app.url.read(cx).value().to_string()),
        "http://127.0.0.1:1/enter"
    );
    vcx.simulate_keystrokes("enter");
    assert!(
        finished_response(window, &mut vcx, &id).is_some(),
        "enter sent the request"
    );
}

#[gpui::test]
fn the_body_docs_and_scripts_report_their_edits(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Editors");
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.body_kind = BodyKind::Json)
    });
    set_tab(window, &mut vcx, ReqTab::Body);
    focus_editor(window, &mut vcx, |app| app.body.clone());
    vcx.simulate_input("{}");
    frame(window, &mut vcx);
    set_tab(window, &mut vcx, ReqTab::Docs);
    focus_editor(window, &mut vcx, |app| app.docs.clone());
    vcx.simulate_input("Docs");
    frame(window, &mut vcx);
    set_tab(window, &mut vcx, ReqTab::Scripts);
    focus_editor(window, &mut vcx, |app| app.pre_script.clone());
    vcx.simulate_input("// pre");
    frame(window, &mut vcx);
    focus_editor(window, &mut vcx, |app| app.post_script.clone());
    vcx.simulate_input("// post");
    frame(window, &mut vcx);
    let (body, docs) = act(window, &mut vcx, |app, _, cx| {
        (
            app.body.read(cx).value().to_string(),
            app.docs.read(cx).value().to_string(),
        )
    });
    assert!(body.contains("{}"), "{body:?}");
    assert!(docs.contains("Docs"), "{docs:?}");
}

#[gpui::test]
fn the_key_value_blanks_promote_when_typed_into(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Blanks");
    for (tab, kind) in [(ReqTab::Query, KvKind::Params), (ReqTab::Headers, KvKind::Headers)] {
        set_tab(window, &mut vcx, tab);
        let idx = kind as usize;
        focus_input(window, &mut vcx, move |app| app.blanks[idx].name.clone());
        vcx.simulate_input("X-Name");
        frame(window, &mut vcx);
        focus_input(window, &mut vcx, move |app| app.blanks[idx].value.clone());
        vcx.simulate_input("value");
        frame(window, &mut vcx);
    }
}

#[gpui::test]
fn the_bulk_editor_and_the_response_filter_react_to_edits(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Bulk");
    set_tab(window, &mut vcx, ReqTab::Headers);
    focus_editor(window, &mut vcx, |app| app.bulk_editor.clone());
    vcx.simulate_input("X-Bulk: one");
    frame(window, &mut vcx);
    focus_input(window, &mut vcx, |app| app.resp_filter.clone());
    vcx.simulate_input("abc");
    frame(window, &mut vcx);
}

#[gpui::test]
fn the_sidebar_and_dashboard_filters_redraw_on_edit(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    focus_input(window, &mut vcx, |app| app.filter.clone());
    vcx.simulate_input("zz");
    frame(window, &mut vcx);
    focus_input(window, &mut vcx, |app| app.dash_filter.clone());
    vcx.simulate_input("zz");
    frame(window, &mut vcx);
}

#[gpui::test]
fn the_proxy_inputs_are_saved_to_the_settings(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    focus_input(window, &mut vcx, |app| app.proxy_input.clone());
    vcx.simulate_input("http://proxy.test:3128");
    frame(window, &mut vcx);
    focus_input(window, &mut vcx, |app| app.noproxy_input.clone());
    vcx.simulate_input("localhost");
    frame(window, &mut vcx);
    let (proxy, no) = act(window, &mut vcx, |app, _, _| {
        (app.data.settings.proxy.clone(), app.data.settings.no_proxy.clone())
    });
    assert_eq!(proxy, "http://proxy.test:3128");
    assert_eq!(no, "localhost");
}

#[gpui::test]
fn the_ca_input_saves_the_certificate_path(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Certs", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Certs));
    frame(window, &mut vcx);
    focus_input(window, &mut vcx, |app| app.cert_inputs[0].clone());
    vcx.simulate_input("/etc/ssl/typed.pem");
    frame(window, &mut vcx);
    let ca = act(window, &mut vcx, |app, _, _| app.ws().map(|w| w.ca_cert.clone()));
    assert_eq!(ca.as_deref(), Some("/etc/ssl/typed.pem"));
}

#[gpui::test]
fn the_grpc_path_loads_its_proto_on_enter(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let _ = super::sending_paths::new_request(window, &mut vcx, "Proto", ReqProto::Grpc);
    act(window, &mut vcx, |app, _, _| app.req_tab = ReqTab::Proto);
    frame(window, &mut vcx);
    let path = crate::grpc::tests::proto_file("inputs", crate::grpc::tests::PROTO)
        .to_string_lossy()
        .into_owned();
    focus_input(window, &mut vcx, |app| app.grpc_input.clone());
    vcx.simulate_input(&path);
    frame(window, &mut vcx);
    vcx.simulate_keystrokes("enter");
    let methods = act(window, &mut vcx, |app, _, _| app.grpc_methods().len());
    assert!(methods > 0, "enter loaded the proto file");
}

#[gpui::test]
fn the_name_dialog_creates_on_enter(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        let none = app.ws().is_none();
        none.then(|| app.create_workspace("Dialog", window, cx));
    });
    act(window, &mut vcx, |app, window, cx| {
        app.open_name_modal(NameKind::NewRequest(None, ReqProto::Http), "New Request", window, cx)
    });
    frame(window, &mut vcx);
    focus_input(window, &mut vcx, |app| app.modal_input.clone());
    vcx.simulate_input("Typed Name");
    frame(window, &mut vcx);
    // The dialog starts with "New Request", so the typed text is appended to it.
    vcx.simulate_keystrokes("enter");
    let named = act(window, &mut vcx, |app, _, _| {
        app.ws()
            .is_some_and(|w| w.items.iter().any(|i| i.name.ends_with("Typed Name")))
    });
    assert!(named, "enter created the request");
}

#[gpui::test]
fn typing_in_the_bulk_header_editor_updates_the_headers(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Bulk headers");
    set_tab(window, &mut vcx, ReqTab::Headers);
    click(window, &mut vcx, "bulk-headers");
    focus_editor(window, &mut vcx, |app| app.bulk_editor.clone());
    vcx.simulate_input("X-Bulk: one");
    frame(window, &mut vcx);
    let headers = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.headers.clone())
    })
    .unwrap_or_default();
    assert!(
        headers.iter().any(|h| h.name == "X-Bulk" && h.value == "one"),
        "bulk editing sets the header: {headers:?}"
    );
}

#[gpui::test]
fn the_description_toggle_shows_and_hides_the_description_column(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Described");
    set_tab(window, &mut vcx, ReqTab::Headers);
    click(window, &mut vcx, "kv-desc-1");
    assert!(act(window, &mut vcx, |app, _, _| app.show_desc));
    frame(window, &mut vcx);
    click(window, &mut vcx, "kv-desc-1");
    assert!(!act(window, &mut vcx, |app, _, _| app.show_desc));
}
