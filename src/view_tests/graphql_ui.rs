//! GraphQL bodies: fetching the schema and the suggestions the body editor offers.

use super::request_view::click;
use super::sending_paths::{new_request, set_url};
use super::*;
use crate::app::completions_for_test::{BodyCompletions, body_suggestions};
use crate::model::{BodyKind, ReqProto};
use gpui_component::input::{CompletionProvider, Rope};

fn graphql_request(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, url: &str) -> String {
    let id = new_request(window, vcx, "Graph", ReqProto::Http);
    set_url(window, vcx, url);
    act(window, vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.body_kind = BodyKind::Graphql)
    });
    frame(window, vcx);
    id
}

fn status(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) -> bool {
    vcx.debug_bounds("gql-schema-status").is_some() && act(window, vcx, |app, _, _| app.gql_fetching.is_none())
}

#[gpui::test]
fn fetching_the_schema_feeds_field_suggestions_to_the_body_editor(cx: &mut TestAppContext) {
    let answer = crate::http::tests_support::sample_introspection().to_string();
    let base = serve(vec![ok_reply(&answer)]);
    let (window, mut vcx) = open_app(cx);
    let id = graphql_request(window, &mut vcx, &base);
    assert!(status(window, &mut vcx));
    assert!(act(window, &mut vcx, |app, _, _| app
        .body_hints
        .borrow()
        .schema
        .is_none()));

    click(window, &mut vcx, "gql-fetch-schema");
    let id2 = id.clone();
    assert!(wait_for(window, &mut vcx, move |app| app
        .gql_schemas
        .contains_key(&id2)));
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Schema fetched: 5 types")
    );
    frame(window, &mut vcx);

    let labels = act(window, &mut vcx, |app, window, cx| {
        let provider = BodyCompletions {
            hints: app.body_hints.clone(),
        };
        let text = "query { users { na";
        let task = provider.completions(
            &Rope::from(text),
            text.len(),
            lsp_types::CompletionContext {
                trigger_kind: lsp_types::CompletionTriggerKind::INVOKED,
                trigger_character: None,
            },
            window,
            cx,
        );
        match futures::executor::block_on(task).expect("completions") {
            lsp_types::CompletionResponse::Array(items) => items.into_iter().map(|i| i.label).collect::<Vec<_>>(),
            lsp_types::CompletionResponse::List(l) => l.items.into_iter().map(|i| i.label).collect(),
        }
    });
    assert_eq!(labels, ["name"]);

    // Another body kind gets no schema suggestions.
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.body_kind = BodyKind::Json)
    });
    frame(window, &mut vcx);
    let hints = act(window, &mut vcx, |app, _, _| app.body_hints.borrow().clone());
    assert!(hints.schema.is_none());
    assert!(body_suggestions(&hints, "{ us", 4).2.is_empty());
}

#[gpui::test]
fn a_server_without_a_schema_says_so(cx: &mut TestAppContext) {
    let base = serve(vec![ok_reply(r#"{"errors":[{"message":"introspection is off"}]}"#)]);
    let (window, mut vcx) = open_app(cx);
    let id = graphql_request(window, &mut vcx, &base);
    click(window, &mut vcx, "gql-fetch-schema");
    assert!(wait_for(window, &mut vcx, |app| app.gql_fetching.is_none()));
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert!(toast.contains("introspection is off"), "{toast}");
    assert!(act(window, &mut vcx, move |app, _, _| !app
        .gql_schemas
        .contains_key(&id)));
}

#[gpui::test]
fn a_schema_fetch_needs_a_url_and_reports_an_answer_that_is_not_json(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    graphql_request(window, &mut vcx, "");
    click(window, &mut vcx, "gql-fetch-schema");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Enter a URL first")
    );

    let base = serve(vec![
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi".into(),
    ]);
    set_url(window, &mut vcx, &base);
    click(window, &mut vcx, "gql-fetch-schema");
    assert!(wait_for(window, &mut vcx, |app| app.gql_fetching.is_none()));
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert!(toast.contains("without JSON"), "{toast}");
}

#[gpui::test]
fn variables_are_suggested_inside_braces_in_any_body(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Vars", ReqProto::Http);
    act(window, &mut vcx, |app, _, cx| {
        app.ws_mut().expect("workspace").base_env = r#"{"host": "example.com", "token": "t"}"#.into();
        app.mutate_req(cx, |r| r.body_kind = BodyKind::Json);
    });
    frame(window, &mut vcx);
    let hints = act(window, &mut vcx, |app, _, _| app.body_hints.borrow().clone());
    let text = r#"{"url": "{{ ho}}"}"#;
    let (start, end, items) = body_suggestions(&hints, text, 14);
    assert_eq!(
        (start, end),
        (9, 16),
        "the closing braces after the cursor are replaced too"
    );
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].insert, "{{ _.host }}");
    assert_eq!(items[0].detail, "example.com");
    let (_, _, tags) = body_suggestions(&hints, "{% uu", 5);
    assert_eq!(tags[0].insert, "{% uuid %}");
}
