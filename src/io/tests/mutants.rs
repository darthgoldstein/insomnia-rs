//! Checks added for mutants that `cargo mutants` found surviving the importers' own tests (see the nightly workflow).
use super::*;
use serde_json::json;

/// An Insomnia v4 export with one workspace and the given resources under it.
fn insomnia(resources: Vec<Value>) -> Vec<Workspace> {
    let mut all = vec![json!({"_id": "wrk_1", "_type": "workspace", "name": "W"})];
    all.extend(resources);
    import(&json!({"_type": "export", "resources": all}).to_string()).expect("import")
}

fn request_with(fields: Value) -> Value {
    let mut r = json!({"_id": "req_1", "_type": "request", "parentId": "wrk_1", "name": "r", "url": "https://a.test"});
    for (k, v) in fields.as_object().expect("object") {
        r[k] = v.clone();
    }
    r
}

fn auth_of(ws: &[Workspace]) -> Auth {
    ws[0].items[0].req().expect("request").auth.clone()
}

#[test]
fn insomnia_basic_digest_bearer_and_api_key_auth_keep_every_field() {
    for (ty, kind) in [("basic", AuthKind::Basic), ("digest", AuthKind::Digest)] {
        let a = auth_of(&insomnia(vec![request_with(json!({"authentication": {
            "type": ty, "username": "u", "password": "p", "disabled": true
        }}))]));
        assert_eq!(
            (a.kind, a.a.as_str(), a.b.as_str(), a.c.as_str(), a.disabled),
            (kind, "u", "p", "Bearer", true),
            "{ty}"
        );
    }
    let a = auth_of(&insomnia(vec![request_with(json!({"authentication": {
        "type": "bearer", "token": "t", "disabled": true
    }}))]));
    assert!(a.disabled);
    let a = auth_of(&insomnia(vec![request_with(json!({"authentication": {
        "type": "apikey", "key": "X-Key", "value": "v", "addTo": "queryParams"
    }}))]));
    assert_eq!((a.a.as_str(), a.b.as_str(), a.c.as_str()), ("X-Key", "v", "query"));
}

#[test]
fn insomnia_body_kind_follows_mime_type_or_text() {
    let kind = |body: Value| {
        insomnia(vec![request_with(json!({"body": body}))])[0].items[0]
            .req()
            .expect("r")
            .body_kind
    };
    assert_eq!(kind(json!({"text": "plain"})), BodyKind::Text);
    assert_eq!(kind(json!({"mimeType": "text/plain"})), BodyKind::Text);
    assert_eq!(kind(json!({})), BodyKind::None);
}

#[test]
fn insomnia_import_gives_fresh_ids_and_reads_the_workspace_environment() {
    let ws = insomnia(vec![
        request_with(json!({})),
        json!({"_id": "env_1", "_type": "environment", "parentId": "wrk_1", "name": "Shared", "data": {"k": "v"}}),
    ]);
    assert_ne!(ws[0].id, "wrk_1");
    assert_ne!(ws[0].items[0].id, "req_1");
    assert!(ws[0].base_env.contains("\"k\""), "{}", ws[0].base_env);
}

#[test]
fn an_insomnia_export_is_recognised_by_its_resources_alone() {
    let text = json!({"resources": [
        {"_id": "wrk_1", "_type": "workspace", "name": "W"},
        {"_id": "req_1", "_type": "request", "parentId": "wrk_1", "name": "r", "url": "https://a.test"}
    ]})
    .to_string();
    assert_eq!(import_any(&text).expect("import")[0].items.len(), 1);
}

#[test]
fn a_disabled_insomnia_header_stays_disabled() {
    let ws = insomnia(vec![request_with(json!({"headers": [
        {"name": "On", "value": "1"},
        {"name": "Off", "value": "0", "disabled": true}
    ]}))]);
    let h = &ws[0].items[0].req().expect("r").headers;
    assert_eq!(h.iter().map(|p| p.enabled).collect::<Vec<_>>(), vec![true, false]);
}

#[test]
fn har_drops_pseudo_headers_and_the_implied_content_type() {
    let v = json!({"log": {"entries": [{"request": {
        "method": "POST", "url": "https://a.test/x",
        "headers": [
            {"name": ":authority", "value": "a.test"},
            {"name": "Content-Type", "value": "application/json"},
            {"name": "X-Keep", "value": "1"}
        ],
        "postData": {"mimeType": "application/json", "text": "{}"}
    }}]}});
    let ws = import_har(&v).expect("har");
    let names: Vec<String> = ws[0].items[0]
        .req()
        .expect("r")
        .headers
        .iter()
        .map(|h| h.name.clone())
        .collect();
    assert_eq!(names, vec!["X-Keep"]);
}

#[test]
fn postman_auth_keeps_every_field() {
    let pm = |auth: Value| {
        let v = json!({"info": {"name": "P"}, "item": [{"name": "r", "request": {"method": "GET", "url": "https://a.test", "auth": auth}}]});
        import_postman(&v).expect("postman")[0].items[0]
            .req()
            .expect("r")
            .auth
            .clone()
    };
    let a = pm(json!({"type": "bearer", "bearer": [{"key": "token", "value": "t"}]}));
    assert_eq!((a.b.as_str(), a.c.as_str()), ("t", "Bearer"));
    let a =
        pm(json!({"type": "basic", "basic": [{"key": "username", "value": "u"}, {"key": "password", "value": "p"}]}));
    assert_eq!((a.a.as_str(), a.b.as_str(), a.c.as_str()), ("u", "p", "Bearer"));
    let a = pm(
        json!({"type": "apikey", "apikey": [{"key": "key", "value": "K"}, {"key": "value", "value": "V"}, {"key": "in", "value": "query"}]}),
    );
    assert_eq!((a.a.as_str(), a.b.as_str(), a.c.as_str()), ("K", "V", "query"));
    let a = pm(json!({"type": "apikey", "apikey": [{"key": "in", "value": "header"}]}));
    assert_eq!(a.c, "header");
}

#[test]
fn postman_form_files_disabled_fields_and_descriptions_are_kept() {
    let v = json!({
        "info": {"name": "P", "description": "About it"},
        "item": [{"name": "r", "request": {
            "method": "POST", "url": "https://a.test",
            "header": [{"key": "Off", "value": "0", "disabled": true}],
            "body": {"mode": "formdata", "formdata": [
                {"key": "doc", "type": "file", "src": "/tmp/a.txt"},
                {"key": "note", "type": "text", "value": "n", "disabled": true}
            ]}
        }}]
    });
    let ws = import_postman(&v).expect("postman");
    assert_eq!(ws[0].description, "About it");
    let r = ws[0].items[0].req().expect("r");
    assert!(!r.headers[0].enabled);
    assert_eq!(r.body_form[0].value, "@/tmp/a.txt");
    assert!(r.body_form[0].enabled);
    assert!(!r.body_form[1].enabled);
}

#[test]
fn a_postman_collection_with_items_but_no_info_imports() {
    let v = json!({"item": [{"name": "r", "request": {"method": "GET", "url": "https://a.test"}}]});
    assert_eq!(import_postman(&v).expect("postman")[0].items.len(), 1);
    assert!(import_postman(&json!({"info": "not an object"})).is_err());
}

#[test]
fn openapi_examples_cover_arrays_dates_and_recursive_schemas() {
    let root = json!({"components": {"schemas": {
        "Node": {"type": "object", "properties": {"next": {"$ref": "#/components/schemas/Node"}}},
        "Either": {"oneOf": [{"$ref": "#/components/schemas/Either"}]},
        "All": {"allOf": [{"$ref": "#/components/schemas/All"}]}
    }}});
    assert_eq!(
        schema_example(&root, &json!({"type": "array", "items": {"type": "integer"}}), 0),
        json!([0])
    );
    assert_eq!(
        schema_example(&root, &json!({"type": "string", "format": "date"}), 0),
        json!("2020-01-01")
    );
    for name in ["Node", "Either", "All"] {
        let schema = json!({"$ref": format!("#/components/schemas/{name}")});
        // Each recursion goes one level deeper, so a self-referencing schema stops instead of looping.
        let _ = schema_example(&root, &schema, 0);
    }
    // Seven nested properties: the seventh level is still built, the eighth is cut off.
    let mut deep = json!({"type": "integer"});
    for _ in 0..6 {
        deep = json!({"type": "object", "properties": {"x": deep}});
    }
    assert_eq!(
        schema_example(&root, &deep, 0),
        json!({"x": {"x": {"x": {"x": {"x": {"x": 0}}}}}})
    );
}

/// `levels` schemas nested inside each other with `wrap`, around `leaf`.
fn nested(levels: usize, leaf: Value, wrap: impl Fn(Value) -> Value) -> Value {
    (0..levels).fold(leaf, |inner, _| wrap(inner))
}

#[test]
fn an_example_stops_growing_past_the_depth_limit_through_every_kind_of_nesting() {
    let root = json!({});
    let leaf = json!({ "type": "string", "example": "deep" });

    let props = nested(
        10,
        leaf.clone(),
        |s| json!({ "type": "object", "properties": { "a": s } }),
    );
    let mut cur = schema_example(&root, &props, 0);
    let mut levels = 0;
    while let Some(next) = cur.get("a").cloned() {
        cur = next;
        levels += 1;
    }
    assert_eq!(levels, 7, "properties nest seven deep, then stop");
    assert!(cur.is_null());

    let all_of = nested(
        10,
        json!({ "properties": { "x": leaf.clone() } }),
        |s| json!({ "allOf": [s] }),
    );
    assert_eq!(
        schema_example(&root, &all_of, 0),
        json!({}),
        "allOf past the limit adds nothing"
    );

    let one_of = nested(10, leaf.clone(), |s| json!({ "oneOf": [s] }));
    assert_eq!(
        schema_example(&root, &one_of, 0),
        Value::Null,
        "oneOf past the limit gives null"
    );
    let shallow = nested(3, leaf, |s| json!({ "oneOf": [s] }));
    assert_eq!(schema_example(&root, &shallow, 0), json!("deep"));
}
