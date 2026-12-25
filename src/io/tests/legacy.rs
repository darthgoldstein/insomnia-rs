//! Older Insomnia exports, Postman environment files and pieces of HAR captures.

use super::*;

fn requests(w: &Workspace) -> Vec<(&Item, &RequestData)> {
    w.items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Request(r) => Some((it, r.as_ref())),
            ItemKind::Folder => None,
        })
        .collect()
}

fn folder_named<'a>(w: &'a Workspace, name: &str) -> &'a Item {
    w.items
        .iter()
        .find(|i| i.is_folder() && i.name == name)
        .expect("folder")
}

#[test]
fn a_format_1_export_keeps_its_folders_bodies_auth_and_folder_variables() {
    let text = r#"{
      "_type": "export", "__export_format": 1,
      "items": [{
        "_type": "request_group", "name": "Accounts",
        "environments": { "base": { "host": "https://api.example.com" } },
        "requests": [
          { "_type": "request", "name": "Create", "method": "PUT", "url": "{{ host }}/accounts",
            "body": "{\"a\": 1}", "__insomnia": { "format": "json" },
            "params": [{ "name": "dry", "value": "1" }],
            "authentication": { "username": "ann", "password": "pw" } },
          { "_type": "request", "url": "{{ host }}/login",
            "body": "user=ann%20lee&remember", "__insomnia": { "format": "form" } },
          { "_type": "request" }
        ]
      }]
    }"#;
    let ws = import_any(text).expect("format 1 imports");
    assert_eq!(ws.len(), 1);
    let w = &ws[0];
    let folder = folder_named(w, "Accounts");
    let settings = w.folders.get(&folder.id).expect("folder keeps its variables");
    assert!(settings.environment.contains("api.example.com"));

    let reqs = requests(w);
    assert_eq!(reqs.len(), 3);
    assert!(
        reqs.iter()
            .all(|(it, _)| it.parent.as_deref() == Some(folder.id.as_str()))
    );

    let (create, json) = reqs[0];
    assert_eq!(create.name, "Create");
    assert_eq!(json.method, "PUT");
    assert_eq!(json.body_kind, BodyKind::Json);
    assert_eq!(json.body_text, "{\"a\": 1}");
    assert_eq!(json.params[0].name, "dry");
    assert_eq!(json.auth.kind, AuthKind::Basic);
    assert_eq!((json.auth.a.as_str(), json.auth.b.as_str()), ("ann", "pw"));
    assert!(
        json.headers
            .iter()
            .any(|h| h.name == "Content-Type" && h.value == "application/json")
    );

    let (login, form) = reqs[1];
    assert_eq!(
        login.name, "{{ host }}/login",
        "an unnamed request is named after its URL"
    );
    assert_eq!(form.method, "GET", "the method defaults to GET");
    assert_eq!(form.body_kind, BodyKind::FormUrlEncoded);
    let fields: Vec<(&str, &str)> = form
        .body_form
        .iter()
        .map(|p| (p.name.as_str(), p.value.as_str()))
        .collect();
    assert_eq!(fields, [("user", "ann lee"), ("remember", "")]);

    assert_eq!(
        reqs[2].0.name, "Request 3",
        "a request with no name or URL still gets one"
    );
    assert_eq!(reqs[2].1.body_kind, BodyKind::None);
}

#[test]
fn a_format_1_body_follows_its_own_content_type_header() {
    let text = r#"{ "__export_format": 1, "items": [{ "_type": "request_group", "requests": [
      { "_type": "request", "headers": [{ "name": "content-type", "value": "multipart/form-data" }],
        "body": "a=1&b=2", "__insomnia": { "format": "form" } }
    ]}]}"#;
    let ws = import_any(text).unwrap();
    let (_, r) = requests(&ws[0])[0];
    assert_eq!(r.body_kind, BodyKind::Multipart);
    assert_eq!(r.body_form.len(), 2);
    assert_eq!(
        r.headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("content-type"))
            .count(),
        1,
        "the format never adds a second Content-Type"
    );
}

#[test]
fn a_format_2_export_without_a_workspace_still_imports() {
    let text = r#"{ "_type": "export", "__export_format": 2, "resources": [
      { "_id": "g1", "_type": "request_group", "parentId": "__WORKSPACE_ID__", "name": "Users",
        "environment": { "token": "abc" } },
      { "_id": "r1", "_type": "request", "parentId": "g1", "name": "List", "method": "GET",
        "url": "https://example.com/users", "body": "<a/>",
        "headers": [{ "name": "Content-Type", "value": "application/xml; charset=utf-8" }],
        "authentication": { "username": "{{ token }}", "password": "" } },
      { "_id": "r2", "_type": "request", "parentId": "g1", "name": "Note", "body": "hello" }
    ]}"#;
    let ws = import_any(text).expect("format 2 imports");
    let w = &ws[0];
    let folder = folder_named(w, "Users");
    assert!(w.folders[&folder.id].environment.contains("abc"));
    let reqs = requests(w);
    assert_eq!(reqs[0].1.body_kind, BodyKind::Xml);
    assert_eq!(reqs[0].1.body_text, "<a/>");
    assert_eq!(reqs[0].1.auth.kind, AuthKind::Basic);
    assert_eq!(reqs[0].1.auth.a, "{{ token }}");
    assert_eq!(
        reqs[1].1.body_kind,
        BodyKind::Text,
        "a body with no Content-Type is text"
    );
    assert_eq!(reqs[1].1.body_text, "hello");
}

#[test]
fn a_format_2_auth_with_a_type_is_left_to_the_format_4_reader() {
    let text = r#"{ "__export_format": 2, "resources": [
      { "_id": "r1", "_type": "request", "parentId": "__WORKSPACE_ID__",
        "authentication": { "type": "bearer", "token": "t" } }
    ]}"#;
    let ws = import_any(text).unwrap();
    let (_, r) = requests(&ws[0])[0];
    assert_eq!(r.auth.kind, AuthKind::Bearer);
    assert_eq!(r.auth.b, "t");
}

#[test]
fn an_export_of_an_empty_workspace_imports_as_an_empty_collection() {
    let json = r#"{ "_type": "export", "__export_format": 4,
      "resources": [{ "_id": "wrk_1", "_type": "workspace", "parentId": null, "name": "Empty" }] }"#;
    let yaml =
        "_type: export\n__export_format: 4\nresources:\n  - _id: wrk_2\n    _type: workspace\n    name: Empty too\n";
    for (text, name) in [(json, "Empty"), (yaml, "Empty too")] {
        let ws = import_any(text).expect("an empty workspace imports");
        assert_eq!(ws.len(), 1);
        assert_eq!(ws[0].name, name);
        assert!(ws[0].items.is_empty());
    }
}

#[test]
fn a_postman_environment_keeps_only_its_enabled_values() {
    let text = r#"{ "name": "Staging", "_postman_variable_scope": "environment", "values": [
      { "key": "host", "value": "https://staging.example.com", "enabled": true },
      { "key": "secret", "value": "off", "enabled": false },
      { "key": "port", "value": "8080" }
    ]}"#;
    let env = postman_environment(text).expect("a Postman environment");
    assert_eq!(env.name, "Staging");
    let data: Value = serde_json::from_str(&env.data).unwrap();
    assert_eq!(data, json!({ "host": "https://staging.example.com", "port": "8080" }));

    let ws = import_any(text).expect("imports on its own too");
    assert_eq!(ws[0].name, "Staging");
    assert_eq!(ws[0].environments.len(), 1);
    assert_eq!(ws[0].environments[0].name, "Staging");
}

#[test]
fn a_postman_environment_without_a_name_gets_one() {
    let env = r#"{ "_postman_variable_scope": "environment", "values": [] }"#;
    let globals = r#"{ "_postman_variable_scope": "globals", "values": [] }"#;
    assert_eq!(postman_environment(env).unwrap().name, "Postman Environment");
    assert_eq!(postman_environment(globals).unwrap().name, "Postman Globals");
    assert!(postman_environment(r#"{ "values": [] }"#).is_none());
    assert!(postman_environment("not json").is_none());
}

#[test]
fn a_bare_har_request_imports_under_its_comment() {
    let text = r#"{ "method": "DELETE", "url": "https://example.com/items/1", "comment": "Remove item" }"#;
    let ws = import_any(text).expect("a bare HAR request imports");
    let (it, r) = requests(&ws[0])[0];
    assert_eq!(it.name, "Remove item");
    assert_eq!(r.method, "DELETE");
    assert_eq!(r.url, "https://example.com/items/1");
}

#[test]
fn a_single_har_entry_imports() {
    let text = r#"{ "request": { "method": "GET", "url": "https://example.com/a?x=1",
      "queryString": [{ "name": "x", "value": "1" }] } }"#;
    let ws = import_any(text).expect("a HAR entry imports");
    let (it, r) = requests(&ws[0])[0];
    assert_eq!(it.name, "GET /a");
    assert_eq!(r.url, "https://example.com/a");
    assert_eq!(r.params[0].name, "x");
}

#[test]
fn har_fields_without_a_mime_type_pick_the_form_kind_from_their_fields() {
    let plain = r#"{ "method": "POST", "url": "https://example.com",
      "postData": { "params": [{ "name": "a", "value": "1" }], "text": "" } }"#;
    let ws = import_any(plain).unwrap();
    let (_, r) = requests(&ws[0])[0];
    assert_eq!(r.body_kind, BodyKind::FormUrlEncoded);
    assert_eq!(
        (r.body_form[0].name.as_str(), r.body_form[0].value.as_str()),
        ("a", "1")
    );

    let with_file = r#"{ "method": "POST", "url": "https://example.com", "postData": { "params": [
      { "name": "upload", "fileName": "/tmp/report.pdf" }, { "name": "note", "value": "hi", "fileName": null }
    ]}}"#;
    let ws = import_any(with_file).unwrap();
    let (_, r) = requests(&ws[0])[0];
    assert_eq!(r.body_kind, BodyKind::Multipart);
    let fields: Vec<(&str, &str)> = r
        .body_form
        .iter()
        .map(|p| (p.name.as_str(), p.value.as_str()))
        .collect();
    assert_eq!(fields, [("upload", "@/tmp/report.pdf"), ("note", "hi")]);
}

#[test]
fn an_empty_har_post_data_leaves_no_body() {
    let text = r#"{ "log": { "entries": [{ "request": { "method": "POST", "url": "https://example.com",
      "postData": {} } }] } }"#;
    let ws = import_any(text).unwrap();
    let (_, r) = requests(&ws[0])[0];
    assert_eq!(r.body_kind, BodyKind::None);
}

#[test]
fn an_object_that_only_looks_like_a_request_needs_both_method_and_url() {
    assert!(import_any(r#"{ "method": "GET" }"#).is_err());
    assert!(import_any(r#"{ "url": "https://example.com" }"#).is_err());
}

#[test]
fn a_format_1_request_outside_any_folder_and_every_named_format_import() {
    let text = r#"{ "__export_format": 1, "items": [
      { "_type": "request", "name": "Loose", "body": "<a/>", "__insomnia": { "format": "xml" } },
      { "_type": "request_group", "name": "", "requests": [
        { "_type": "request", "name": "Plain", "body": "hi", "__insomnia": { "format": "text" } },
        { "_type": "request", "name": "Odd", "body": "?", "__insomnia": { "format": "yaml-ish" } }
      ]}
    ]}"#;
    let ws = import_any(text).unwrap();
    let w = &ws[0];
    let reqs = requests(w);
    assert_eq!(reqs[0].0.name, "Loose");
    assert_eq!(reqs[0].0.parent, None, "a request outside a folder sits at the top");
    assert_eq!(reqs[0].1.body_kind, BodyKind::Xml);
    assert_eq!(reqs[1].1.body_kind, BodyKind::Text);
    assert_eq!(reqs[1].1.body_text, "hi");
    assert_eq!(
        reqs[2].1.body_kind,
        BodyKind::Text,
        "an unknown format keeps the body as text"
    );
    assert!(reqs[2].1.headers.is_empty(), "an unknown format adds no Content-Type");
    assert!(folder_named(w, "Imported folder").is_folder());
}

#[test]
fn format_2_keeps_its_other_resources_and_ignores_empty_auth() {
    let text = r#"{ "__export_format": 2, "resources": [
      { "_id": "wrk_1", "_type": "workspace", "name": "Mine" },
      { "_id": "env_1", "_type": "environment", "parentId": "wrk_1", "name": "Base Environment", "data": { "a": 1 } },
      { "_id": "g1", "_type": "request_group", "parentId": "wrk_1", "name": "No vars" },
      { "_id": "r1", "_type": "request", "parentId": "g1", "authentication": {} },
      { "_id": "r2", "_type": "request", "parentId": "g1", "authentication": "basic" }
    ]}"#;
    let ws = import_any(text).unwrap();
    assert_eq!(ws.len(), 1, "a workspace in the export is used, not a made-up one");
    let w = &ws[0];
    assert_eq!(w.name, "Mine");
    assert!(w.base_env.contains("\"a\""));
    let folder = folder_named(w, "No vars");
    assert!(
        !w.folders.contains_key(&folder.id),
        "a folder without variables gets no settings"
    );
    for (_, r) in requests(w) {
        assert_eq!(r.auth.kind, AuthKind::None);
    }
}
