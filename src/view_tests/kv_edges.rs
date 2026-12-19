//! Key/value tables and path parameters: the bulk editor for query parameters, path rows that are
//! kept when the URL changes again, focus events on table inputs, and a bulk toggle with no request.

use super::inputs::{focus_editor, focus_input};
use super::sending_paths::{new_request, set_url};
use super::*;
use crate::app::{KvKind, ReqTab};
use crate::model::ReqProto;

#[gpui::test]
fn the_bulk_editor_writes_query_parameters_on_the_query_tab(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Bulk params", ReqProto::Http);
    act(window, &mut vcx, |app, window, cx| {
        app.toggle_bulk(KvKind::Params, window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.req_tab = ReqTab::Query);
    focus_editor(window, &mut vcx, |app| app.bulk_editor.clone());
    vcx.simulate_input("page: 2");
    frame(window, &mut vcx);
    let params = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| {
            r.params
                .iter()
                .map(|p| (p.name.clone(), p.value.clone()))
                .collect::<Vec<_>>()
        })
    })
    .unwrap_or_default();
    assert_eq!(params, vec![("page".to_string(), "2".to_string())]);
}

#[gpui::test]
fn path_parameters_are_kept_when_the_url_changes_without_new_names(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Path rows", ReqProto::Http);
    set_url(window, &mut vcx, "http://h.test/users/:id");
    act(window, &mut vcx, |app, window, cx| app.sync_path_rows(window, cx));
    assert_eq!(act(window, &mut vcx, |app, _, _| app.path_rows.len()), 1);

    set_url(window, &mut vcx, "http://h.test/users/:id/posts");
    act(window, &mut vcx, |app, window, cx| app.sync_path_rows(window, cx));
    assert_eq!(act(window, &mut vcx, |app, _, _| app.path_rows.len()), 1);

    focus_input(window, &mut vcx, |app| app.path_rows[0].1.clone());
    frame(window, &mut vcx);
}

#[gpui::test]
fn focusing_a_table_input_does_not_count_as_an_edit(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Focus rows", ReqProto::Http);
    let before = act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.headers.len()));
    focus_input(window, &mut vcx, |app| app.blanks[1].name.clone());
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.active_req().map(|r| r.headers.len())),
        before
    );
}

#[gpui::test]
fn leaving_bulk_mode_without_a_request_does_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.toggle_bulk(KvKind::Headers, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.toggle_bulk(KvKind::Headers, window, cx)
    });
    assert!(act(window, &mut vcx, |app, _, _| !app.bulk));
}
