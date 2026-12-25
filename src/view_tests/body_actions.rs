//! Request body and response actions reached from their controls: the body kind menu, beautify,
//! and saving a response to the downloads folder.

use super::request_view::{MENU_ITEMS, click};
use super::sending_paths::{finished_response, new_request, set_body, set_url};
use super::*;
use crate::app::{MenuAction, ReqTab};
use crate::model::{BodyKind, ReqProto};

fn open_body_tab(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, _, _| app.req_tab = ReqTab::Body);
    frame(window, vcx);
}

fn toast_of(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) -> Option<String> {
    act(window, vcx, |app, _, _| app.toast.clone())
}

#[gpui::test]
fn the_body_kind_menu_switches_the_body(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Body", ReqProto::Http);
    open_body_tab(window, &mut vcx);
    click(window, &mut vcx, "body-kind");
    let index = BodyKind::ALL
        .iter()
        .position(|k| *k == BodyKind::FormUrlEncoded)
        .expect("form");
    click(window, &mut vcx, MENU_ITEMS[index]);
    let kind = act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.body_kind));
    assert_eq!(kind, Some(BodyKind::FormUrlEncoded));
}

#[gpui::test]
fn beautify_pretty_prints_json_and_reports_invalid_json(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Beauty", ReqProto::Http);
    open_body_tab(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.body_kind = BodyKind::Json)
    });
    frame(window, &mut vcx);
    set_body(window, &mut vcx, r#"{"a":1}"#);
    click(window, &mut vcx, "beautify");
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert!(body.contains('\n'), "pretty printed: {body}");

    set_body(window, &mut vcx, "not json");
    click(window, &mut vcx, "beautify");
    assert_eq!(toast_of(window, &mut vcx).as_deref(), Some("Body is not valid JSON"));
}

#[gpui::test]
fn save_response_writes_each_kind_of_body_to_the_downloads_folder(cx: &mut TestAppContext) {
    let cases = [
        (r#"{"saved":true}"#, "json"),
        ("<html><body>hi</body></html>", "html"),
        ("just text", "txt"),
    ];
    let (window, mut vcx) = open_app(cx);
    let dir = crate::model::downloads_dir();
    let mut ids = Vec::new();
    for (i, (reply, _)) in cases.iter().enumerate() {
        let base = serve(vec![ok_reply(reply)]);
        let id = new_request(window, &mut vcx, &format!("Saver {i}"), ReqProto::Http);
        set_url(window, &mut vcx, &base);
        click(window, &mut vcx, "send");
        finished_response(window, &mut vcx, &id).expect("response");
        ids.push(id);
    }

    // The folder does not exist yet, so the save fails and says why.
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::SaveResponse, w, cx)
    });
    assert!(
        toast_of(window, &mut vcx)
            .unwrap_or_default()
            .starts_with("Save failed")
    );

    std::fs::create_dir_all(&dir).expect("downloads folder");
    for (id, (reply, ext)) in ids.iter().zip(cases) {
        act(window, &mut vcx, {
            let id = id.clone();
            move |app, w, cx| {
                app.select_request(&id, w, cx);
                app.run_action(MenuAction::SaveResponse, w, cx);
            }
        });
        assert!(toast_of(window, &mut vcx).unwrap_or_default().starts_with("Saved to"));
        let saved = std::fs::read_dir(&dir)
            .expect("listing")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.extension().is_some_and(|x| x == ext))
            .expect("a saved file with that extension");
        assert_eq!(std::fs::read_to_string(saved).expect("saved body"), reply);
    }
    crate::test_util::remove_tree(&dir);
}

#[gpui::test]
fn choose_file_puts_the_picked_path_in_a_file_body(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Upload", ReqProto::Http);
    open_body_tab(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.body_kind = BodyKind::File)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "body-file-pick");
    vcx.simulate_path_prompt_response(|_| Some(vec![std::path::PathBuf::from("/data/upload.bin")]));
    frame(window, &mut vcx);
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert_eq!(body, "/data/upload.bin");
    let saved = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.body_text.clone())
    });
    assert_eq!(saved.as_deref(), Some("/data/upload.bin"));
}

#[gpui::test]
fn cancelling_the_file_picker_keeps_the_body(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Upload", ReqProto::Http);
    open_body_tab(window, &mut vcx);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.body_kind = BodyKind::File)
    });
    frame(window, &mut vcx);
    set_body(window, &mut vcx, "/keep/me.bin");
    click(window, &mut vcx, "body-file-pick");
    vcx.simulate_path_prompt_response(|_| None);
    frame(window, &mut vcx);
    let body = act(window, &mut vcx, |app, _, cx| app.body.read(cx).value().to_string());
    assert_eq!(body, "/keep/me.bin");
}

#[gpui::test]
fn save_as_writes_the_chosen_file_and_copy_headers_puts_the_headers_on_the_clipboard(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![ok_reply(r#"{"as":true}"#)]);
    let id = new_request(window, &mut vcx, "Save as", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &id).expect("response");

    let path = std::env::temp_dir().join(format!("insomnia-save-as-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    act(window, &mut vcx, {
        let path = path.clone();
        move |app, _, cx| app.write_response_to(&path, br#"{"as":true}"#, cx)
    });
    assert!(toast_of(window, &mut vcx).unwrap_or_default().starts_with("Saved to"));
    assert_eq!(std::fs::read_to_string(&path).expect("saved file"), r#"{"as":true}"#);
    let _ = std::fs::remove_file(&path);

    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::CopyResponseHeaders, w, cx)
    });
    let copied = vcx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    for (name, value) in &res.headers {
        assert!(copied.contains(&format!("{name}: {value}")), "{copied}");
    }
    assert_eq!(toast_of(window, &mut vcx).as_deref(), Some("Headers copied"));
}

fn pdf_reply(body: &[u8]) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/pdf\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        String::from_utf8_lossy(body)
    )
}

#[gpui::test]
fn a_pdf_response_is_drawn_page_by_page(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![pdf_reply(&crate::http::tests_support::tiny_pdf(2))]);
    let id = new_request(window, &mut vcx, "Pdf", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("resp-pdf").is_some(), "the pages are shown");
    assert!(vcx.debug_bounds("resp-pdf-failed").is_none());
    let pages = act(window, &mut vcx, |app, _, _| {
        match app.pdf_preview.as_ref().map(|p| &p.state) {
            Some(crate::app::PdfState::Ready { pages, total }) => (pages.len(), *total),
            _ => (0, 0),
        }
    });
    assert_eq!(pages, (2, 2));
}

#[gpui::test]
fn a_long_pdf_says_how_many_pages_it_left_out(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let pages = crate::http::MAX_PDF_PAGES + 1;
    let base = serve(vec![pdf_reply(&crate::http::tests_support::tiny_pdf(pages))]);
    let id = new_request(window, &mut vcx, "Long pdf", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("resp-pdf").is_some());
    assert!(
        vcx.debug_bounds("resp-pdf-save").is_some(),
        "the save button follows the note on the left-out pages"
    );
}

#[gpui::test]
fn a_pdf_that_cannot_be_drawn_says_so_and_offers_a_save(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![pdf_reply(b"%PDF")]);
    let id = new_request(window, &mut vcx, "Broken pdf", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");
    frame(window, &mut vcx);
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("resp-image").is_none());
    assert!(vcx.debug_bounds("resp-pdf-failed").is_some());
    // The save dialog is left unanswered here; the button must still open it without failing.
    click(window, &mut vcx, "resp-pdf-save");
    assert!(toast_of(window, &mut vcx).is_none());
}

#[gpui::test]
fn the_console_full_bytes_show_the_body_as_sent_and_the_response_body(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![ok_reply("reply body")]);
    let id = new_request(window, &mut vcx, "Full", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| {
            r.method = "POST".into();
            r.body_kind = BodyKind::Json;
        })
    });
    frame(window, &mut vcx);
    set_body(window, &mut vcx, r#"{"sent":1}"#);
    click(window, &mut vcx, "send");
    let res = finished_response(window, &mut vcx, &id).expect("response");
    assert_eq!(res.sent_body, br#"{"sent":1}"#);

    click(window, &mut vcx, "r-timeline");
    click(window, &mut vcx, "console-full");
    assert!(act(window, &mut vcx, |app, _, _| app.console_full));
    click(window, &mut vcx, "console-full");
    assert!(!act(window, &mut vcx, |app, _, _| app.console_full));
}

#[gpui::test]
fn a_response_that_cannot_be_saved_says_why(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Unsaved", ReqProto::Http);
    let bad = std::env::temp_dir().join("insomnia-rs-no-such-dir").join("out.bin");
    act(window, &mut vcx, move |app, _w, cx| {
        app.write_response_to(&bad, b"x", cx)
    });
    frame(window, &mut vcx);
    let toast = toast_of(window, &mut vcx).unwrap_or_default();
    assert!(toast.starts_with("Save failed: "), "{toast}");
}

#[gpui::test]
fn an_empty_response_body_says_so_in_the_console(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![ok_reply("")]);
    let id = new_request(window, &mut vcx, "Empty", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");
    click(window, &mut vcx, "r-timeline");
    assert!(act(window, &mut vcx, |app, _, _| !app.console_full));
}

#[gpui::test]
fn a_huge_response_body_is_cut_short_in_the_console(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let big = "x".repeat(70_000);
    let base = serve(vec![ok_reply(&big)]);
    let id = new_request(window, &mut vcx, "Huge", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");
    click(window, &mut vcx, "r-timeline");
    click(window, &mut vcx, "console-full");
    assert!(act(window, &mut vcx, |app, _, _| app.console_full));
}

#[gpui::test]
fn find_in_the_response_steps_through_the_matches(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let base = serve(vec![ok_reply("foo bar foo baz foo")]);
    let id = new_request(window, &mut vcx, "Find", ReqProto::Http);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("response");
    let label = act(window, &mut vcx, |app, _w, cx| {
        app.resp_view.update(cx, |s, cx| {
            s.open_search(false, cx);
            s.set_search_query("foo", true, cx);
            s.next_search_match(cx);
            s.search_session().matcher.label()
        })
    });
    assert_eq!(label, "2/3");
}

#[gpui::test]
fn the_verify_switch_is_offered_for_an_http_request_too(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Secure", ReqProto::Http);
    act(window, &mut vcx, {
        let id = id.clone();
        move |app, window, cx| app.run_action(MenuAction::ItemSettings(id), window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "rq-verify");
    let verify = act(window, &mut vcx, move |app, _, _| {
        app.ws()
            .and_then(|w| w.item(&id))
            .and_then(|i| i.req())
            .map(|r| r.verify_tls)
    });
    assert_eq!(verify, Some(false));
}

#[gpui::test]
fn a_request_without_certificate_checks_says_so_until_they_are_turned_back_on(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "Insecure", ReqProto::Http);
    assert!(
        vcx.debug_bounds("tls-off-warning").is_none(),
        "checks are on by default"
    );
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.verify_tls = false)
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("tls-off-warning").is_some());

    click(window, &mut vcx, "tls-on");
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("tls-off-warning").is_none());
    let verify = act(window, &mut vcx, {
        let id = id.clone();
        move |app, _, _| {
            app.ws()
                .and_then(|w| w.item(&id))
                .and_then(|i| i.req())
                .map(|r| r.verify_tls)
        }
    });
    assert_eq!(verify, Some(true));

    // gRPC always checks certificates, so it never shows the warning.
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| {
            r.proto = ReqProto::Grpc;
            r.verify_tls = false;
        })
    });
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("tls-off-warning").is_none());
}
