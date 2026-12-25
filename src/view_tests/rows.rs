//! Key-value tables, path parameters, the bulk editor, query import and URL variable autocomplete, through the app.

use super::*;
use crate::app::{KvKind, ReqTab};

pub(super) fn new_http(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, name: &str) {
    act(window, vcx, |app, window, cx| {
        let none = app.ws().is_none();
        none.then(|| app.create_workspace("Rows", window, cx));
    });
    act(window, vcx, |app, window, cx| {
        app.create_request(name, None, ReqProto::Http, window, cx)
    });
    frame(window, vcx);
}

fn set_url(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, url: &str) {
    let url = url.to_string();
    act(window, vcx, move |app, window, cx| {
        app.url.update(cx, |s, cx| s.set_value(url, window, cx));
    });
    frame(window, vcx);
}

fn with_row_name(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, kind: KvKind, idx: usize, text: &str) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        let row = app.rows(kind)[idx].clone();
        row.name.update(cx, |s, cx| s.set_value(text, window, cx));
    });
}

#[gpui::test]
fn typing_in_a_table_row_saves_the_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Typed");
    act(window, &mut vcx, |app, window, cx| {
        app.req_tab = ReqTab::Headers;
        app.add_row(KvKind::Headers, window, cx)
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        let row = app.headers[0].clone();
        row.name.update(cx, |s, cx| s.focus(window, cx));
    });
    frame(window, &mut vcx);
    vcx.simulate_input("X-Typed");
    frame(window, &mut vcx);
    let saved = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.headers.iter().any(|h| h.name == "X-Typed"))
    });
    assert_eq!(saved, Some(true));
}

#[gpui::test]
fn the_blank_row_is_promoted_only_when_it_has_text(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Promote");
    // Nothing typed: promoting does nothing.
    act(window, &mut vcx, |app, window, cx| {
        app.promote_blank(KvKind::Params, 0, window, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| app.params.is_empty()));

    // Fill one side of a table's blank row (0 = params, 1 = headers, 2 = form) with text.
    let fill = |table: usize, side: usize| {
        move |app: &mut Rustomnia, window: &mut gpui::Window, cx: &mut gpui::Context<Rustomnia>| {
            let b = app.blanks[table].clone();
            let e = if side == 0 { b.name } else { b.value };
            e.update(cx, |s, cx| s.set_value("from-blank".to_string(), window, cx));
        }
    };
    act(window, &mut vcx, fill(0, 0));
    act(window, &mut vcx, |app, window, cx| {
        app.promote_blank(KvKind::Params, 0, window, cx)
    });
    frame(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.params.len()), 1);

    // Text in the value side alone is enough to make a row, and promotion takes the caret side.
    act(window, &mut vcx, fill(2, 1));
    act(window, &mut vcx, |app, window, cx| {
        app.promote_blank(KvKind::Form, 1, window, cx)
    });
    assert_eq!(act(window, &mut vcx, |app, _, _| app.form.len()), 1);
    act(window, &mut vcx, fill(1, 0));
    act(window, &mut vcx, |app, window, cx| {
        app.promote_blank(KvKind::Headers, 0, window, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| app.headers.len() == 1));
}

#[gpui::test]
fn delete_all_rows_empties_the_table(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Delete");
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Params, window, cx);
        app.add_row(KvKind::Params, window, cx);
    });
    act(window, &mut vcx, |app, window, cx| {
        app.remove_row(KvKind::Params, 0, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.remove_row(KvKind::Params, 99, window, cx)
    });
    assert_eq!(act(window, &mut vcx, |app, _, _| app.params.len()), 1);
    act(window, &mut vcx, |app, window, cx| {
        app.delete_all_rows(KvKind::Params, window, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| app.params.is_empty()));
}

#[gpui::test]
fn toggling_a_row_flips_whether_it_is_sent(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Toggle");
    act(window, &mut vcx, |app, window, cx| {
        app.add_row(KvKind::Headers, window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.toggle_row(KvKind::Headers, 0, cx));
    assert!(!act(window, &mut vcx, |app, _, _| app.headers[0].enabled));
    act(window, &mut vcx, |app, _, cx| app.toggle_row(KvKind::Headers, 9, cx));
}

#[gpui::test]
fn path_parameters_follow_the_url_and_keep_their_values(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Paths");
    set_url(window, &mut vcx, "https://h.test/users/:id/posts/:post");
    act(window, &mut vcx, |app, window, cx| app.sync_path_rows(window, cx));
    frame(window, &mut vcx);
    let names = act(window, &mut vcx, |app, _, _| {
        app.path_rows.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
    });
    assert_eq!(names, vec!["id".to_string(), "post".to_string()]);

    // Typing a value into a path parameter stores it on the request.
    act(window, &mut vcx, |app, _, _| {
        app.req_tab = ReqTab::Query;
        app.path_rows[0].1.clone()
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        let e = app.path_rows[0].1.clone();
        e.update(cx, |s, cx| s.focus(window, cx));
    });
    vcx.simulate_input("42");
    frame(window, &mut vcx);
    let stored = act(window, &mut vcx, |app, _, _| {
        app.active_req()
            .and_then(|r| r.path_params.iter().find(|p| p.name == "id").map(|p| p.value.clone()))
    });
    assert_eq!(stored.as_deref(), Some("42"));

    // Removing a segment drops its row; putting it back restores the saved value.
    set_url(window, &mut vcx, "https://h.test/users/:id");
    act(window, &mut vcx, |app, window, cx| app.sync_path_rows(window, cx));
    assert_eq!(act(window, &mut vcx, |app, _, _| app.path_rows.len()), 1);
    set_url(window, &mut vcx, "https://h.test/users/:id/posts/:post");
    act(window, &mut vcx, |app, window, cx| app.sync_path_rows(window, cx));
    let restored = act(window, &mut vcx, |app, _, cx| {
        app.path_rows[0].1.read(cx).value().to_string()
    });
    assert_eq!(restored, "42");
}

#[gpui::test]
fn the_bulk_editor_round_trips_enabled_and_disabled_rows(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Bulk");
    // Bulk edits go to whichever table the Headers or Query tab shows.
    act(window, &mut vcx, |app, window, cx| {
        app.req_tab = ReqTab::Headers;
        app.add_row(KvKind::Headers, window, cx)
    });
    with_row_name(window, &mut vcx, KvKind::Headers, 0, "Accept");
    act(window, &mut vcx, |app, window, cx| {
        app.toggle_bulk(KvKind::Headers, window, cx)
    });
    let text = act(window, &mut vcx, |app, _, cx| {
        app.bulk_editor.read(cx).value().to_string()
    });
    assert!(text.starts_with("Accept: "), "{text}");

    act(window, &mut vcx, |app, window, cx| {
        app.bulk_editor.update(cx, |s, cx| {
            s.set_value(
                "Accept: text/plain\n\n//X-Off: 1\nno colon here\n".to_string(),
                window,
                cx,
            )
        });
    });
    act(window, &mut vcx, |app, _, cx| app.on_bulk_change(cx));
    let headers = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| r.headers.clone()).unwrap_or_default()
    });
    assert_eq!(headers.len(), 3);
    assert!(!headers[1].enabled && headers[1].name == "X-Off");
    assert_eq!(headers[2].name, "no colon here");
    assert_eq!(headers[2].value, "");

    act(window, &mut vcx, |app, window, cx| {
        app.toggle_bulk(KvKind::Headers, window, cx)
    });
    assert_eq!(act(window, &mut vcx, |app, _, _| app.headers.len()), 3);
    // Bulk changes are ignored while the table is showing.
    act(window, &mut vcx, |app, _, cx| app.on_bulk_change(cx));
}

#[gpui::test]
fn bulk_edits_of_the_headers_tab_write_headers(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "BulkHeaders");
    act(window, &mut vcx, |app, window, cx| {
        app.req_tab = ReqTab::Headers;
        app.toggle_bulk(KvKind::Headers, window, cx);
        app.bulk_editor
            .update(cx, |s, cx| s.set_value("X-A: 1".to_string(), window, cx));
    });
    act(window, &mut vcx, |app, _, cx| app.on_bulk_change(cx));
    let headers = act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.headers.len()));
    assert_eq!(headers, Some(1));
}

#[gpui::test]
fn query_strings_move_from_the_url_into_the_params_table(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Query");
    set_url(window, &mut vcx, "https://h.test/x");
    act(window, &mut vcx, |app, window, cx| {
        app.import_query_from_url(window, cx)
    });
    frame(window, &mut vcx);
    let msg = act(window, &mut vcx, |app, _, _| app.toast.clone());
    assert_eq!(msg.as_deref(), Some("The URL has no query string"));

    set_url(window, &mut vcx, "https://h.test/x?a=1&b&c=3#frag");
    act(window, &mut vcx, |app, window, cx| {
        app.import_query_from_url(window, cx)
    });
    frame(window, &mut vcx);
    let (url, names) = act(window, &mut vcx, |app, _, cx| {
        (
            app.url.read(cx).value().to_string(),
            app.params
                .iter()
                .map(|r| r.name.read(cx).value().to_string())
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(url, "https://h.test/x");
    assert_eq!(names, vec!["a", "b", "c"]);
}

pub(super) fn env_with_host(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, _, _| {
        app.ws_mut().expect("workspace").base_env = "{\"host\": \"api.test\", \"nested\": {\"deep\": 1}}".into();
    });
}

#[gpui::test]
fn url_variables_autocomplete_from_the_environment(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Auto");
    env_with_host(window, &mut vcx);
    set_url(window, &mut vcx, "https://{{ ho");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    let items = act(window, &mut vcx, |app, _, _| app.ac.as_ref().map(|a| a.items.clone()));
    assert_eq!(items, Some(vec!["_.host".to_string()]));

    act(window, &mut vcx, |app, window, cx| {
        app.accept_autocomplete(0, window, cx)
    });
    frame(window, &mut vcx);
    let url = act(window, &mut vcx, |app, _, cx| app.url.read(cx).value().to_string());
    assert_eq!(url, "https://{{ _.host }}");
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_none()));
}

#[gpui::test]
fn autocomplete_stays_quiet_when_nothing_matches_or_the_variable_is_closed(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Quiet");
    env_with_host(window, &mut vcx);
    set_url(window, &mut vcx, "{{ zzz");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_none()));
    set_url(window, &mut vcx, "{{ host }} rest");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_none()));
    // Accepting with nothing offered, or a bad index, changes nothing.
    act(window, &mut vcx, |app, window, cx| {
        app.accept_autocomplete(0, window, cx)
    });
    set_url(window, &mut vcx, "{{ ho");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    act(window, &mut vcx, |app, window, cx| {
        app.accept_autocomplete(5, window, cx)
    });
    let url = act(window, &mut vcx, |app, _, cx| app.url.read(cx).value().to_string());
    assert_eq!(url, "{{ ho");
}
