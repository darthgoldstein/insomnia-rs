//! Edge cases of each importer and exporter that the format-level tests do not reach.

use super::*;
use crate::io::openapi::schema_example;
use crate::io::postman::pm_vars;

fn resources(text: &str) -> Vec<Workspace> {
    import_any(text).expect("imports")
}

#[test]
fn insomnia_requests_whose_folder_chain_loops_are_skipped() {
    // a -> b -> a never reaches the workspace, so the request is dropped instead of looping forever.
    let text = r#"{"_type":"export","__export_format":4,"resources":[
        {"_id":"wrk_1","_type":"workspace","name":"W"},
        {"_id":"fld_a","_type":"request_group","parentId":"fld_b","name":"A"},
        {"_id":"fld_b","_type":"request_group","parentId":"fld_a","name":"B"},
        {"_id":"req_x","_type":"request","parentId":"fld_a","name":"lost","method":"GET","url":"https://a.test"},
        {"_id":"req_ok","_type":"request","parentId":"wrk_1","name":"kept","method":"GET","url":"https://a.test"}]}"#;
    let ws = resources(text);
    let names: Vec<_> = ws[0].items.iter().map(|i| i.name.clone()).collect();
    assert_eq!(names, vec!["kept".to_string()]);
}

#[test]
fn insomnia_bearer_tokens_default_their_prefix_and_keep_a_custom_one() {
    let doc = |prefix: &str| {
        format!(
            r#"{{"_type":"export","__export_format":4,"resources":[
            {{"_id":"wrk_1","_type":"workspace","name":"W"}},
            {{"_id":"req_1","_type":"request","parentId":"wrk_1","name":"R","method":"GET","url":"https://a.test",
              "authentication":{{"type":"bearer","token":"t0k","prefix":"{prefix}"}}}}]}}"#
        )
    };
    let auth_of = |text: String| match &resources(&text)[0].items[0].kind {
        ItemKind::Request(r) => (r.auth.kind, r.auth.b.clone(), r.auth.c.clone()),
        _ => panic!("not a request"),
    };
    assert_eq!(auth_of(doc("")), (AuthKind::Bearer, "t0k".into(), "Bearer".into()));
    assert_eq!(auth_of(doc("Token")), (AuthKind::Bearer, "t0k".into(), "Token".into()));
}

#[test]
fn insomnia_environments_go_to_the_base_or_to_the_list() {
    let text = r#"{"_type":"export","__export_format":4,"resources":[
        {"_id":"wrk_1","_type":"workspace","name":"W"},
        {"_id":"env_base","_type":"environment","parentId":"wrk_1","name":"Base Environment","data":{"host":"a"}},
        {"_id":"env_nodata","_type":"environment","parentId":"env_base","name":"Dev"},
        {"_id":"env_other","_type":"environment","parentId":"env_base","name":"Prod","data":{"host":"p"}},
        {"_id":"x_1","_type":"not_a_known_type","parentId":"wrk_1","name":"ignored"}]}"#;
    let ws = resources(text);
    assert!(ws[0].base_env.contains("\"host\""), "{}", ws[0].base_env);
    // A child of the workspace is the base environment; children of the base are the sub-environments.
    let names: Vec<_> = ws[0]
        .environments
        .iter()
        .map(|e| (e.name.clone(), e.data.clone()))
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert_eq!(names[1].0, "Prod");
    assert_eq!(names[0].1, "{}", "an environment without data gets an empty object");
}

#[test]
fn graphql_bodies_without_variables_export_without_them() {
    let mut r = RequestData {
        method: "POST".into(),
        url: "https://a.test/g".into(),
        body_kind: BodyKind::Graphql,
        body_text: "{ me { id } }".into(),
        body_vars: String::new(),
        ..RequestData::default()
    };
    let w = Workspace {
        items: vec![Item {
            id: "req_1".into(),
            name: "G".into(),
            parent: None,
            expanded: true,
            kind: ItemKind::Request(Box::new(r.clone())),
        }],
        ..Workspace::new("W")
    };
    let json = crate::io::insomnia::export_workspace(&w);
    assert!(json.contains("application/graphql"));
    assert!(!json.contains("\\\"variables\\\""), "{json}");
    r.body_vars = "{\"id\": 1}".into();
    let w2 = Workspace {
        items: vec![Item {
            id: "req_2".into(),
            name: "G2".into(),
            parent: None,
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        }],
        ..Workspace::new("W")
    };
    assert!(crate::io::insomnia::export_workspace(&w2).contains("variables"));
}

#[test]
fn har_xml_and_plain_text_bodies_keep_their_kind() {
    let har = |mime: &str| {
        format!(
            r#"{{"log":{{"entries":[{{"request":{{"method":"POST","url":"https://a.test/x","headers":[],"queryString":[],
              "postData":{{"mimeType":"{mime}","text":"<a/>"}}}}}}]}}}}"#
        )
    };
    let kind_of = |text: String| match &resources(&text)[0].items[0].kind {
        ItemKind::Request(r) => r.body_kind,
        _ => panic!("not a request"),
    };
    assert_eq!(kind_of(har("application/xml")), BodyKind::Xml);
    assert_eq!(kind_of(har("text/plain")), BodyKind::Text);
    assert_eq!(kind_of(har("application/json")), BodyKind::Json);
}

#[test]
fn postman_variables_without_a_closing_pair_are_left_alone() {
    assert_eq!(pm_vars("{{ host"), "{{ host");
    assert_eq!(pm_vars("a {{ host }} b {{ open"), "a {{ _.host }} b {{ open");
    assert_eq!(pm_vars("{{$guid}} {{_x}} {{a b}}"), "{{$guid}} {{_x}} {{a b}}");
}

#[test]
fn postman_requests_default_their_method_and_may_have_no_url() {
    let text = r#"{"info":{"schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
        "item":[
          {"name":"no method","request":{"url":"https://a.test/x"}},
          {"name":"no url","request":{"method":"delete"}}]}"#;
    let ws = resources(text);
    assert_eq!(
        ws[0].name, "Postman Collection",
        "a collection without a name gets a default"
    );
    let req = |i: usize| match &ws[0].items[i].kind {
        ItemKind::Request(r) => r.clone(),
        _ => panic!("not a request"),
    };
    assert_eq!(req(0).method, "GET");
    assert_eq!(req(0).url, "https://a.test/x");
    assert_eq!(req(1).method, "DELETE");
    assert_eq!(req(1).url, "");
}

#[test]
fn openapi_schemas_stop_expanding_at_a_fixed_depth() {
    let root = serde_json::json!({
        "components": {"schemas": {"Loop": {"$ref": "#/components/schemas/Loop"}}}
    });
    let out = schema_example(&root, &serde_json::json!({"$ref": "#/components/schemas/Loop"}), 0);
    assert!(out.is_null(), "{out}");
}

#[test]
fn openapi_all_of_ignores_members_that_are_not_objects() {
    let root = serde_json::json!({});
    let schema = serde_json::json!({"allOf": [{"type": "string"}, {"properties": {"a": {"type": "integer"}}}]});
    assert_eq!(schema_example(&root, &schema, 0), serde_json::json!({"a": 0}));
}

#[test]
fn openapi_one_of_with_no_members_falls_back_to_the_type() {
    let root = serde_json::json!({});
    let schema = serde_json::json!({"oneOf": [], "type": "boolean"});
    assert_eq!(schema_example(&root, &schema, 0), serde_json::json!(true));
}

#[test]
fn openapi_objects_without_properties_are_empty() {
    let root = serde_json::json!({});
    assert_eq!(
        schema_example(&root, &serde_json::json!({"type": "object"}), 0),
        serde_json::json!({})
    );
}

#[test]
fn an_openapi_form_body_whose_schema_is_not_an_object_has_no_fields() {
    let v = serde_json::json!({
        "openapi": "3.0.0",
        "info": {"title": "t"},
        "paths": {"/f": {"post": {
            "requestBody": {"content": {"application/x-www-form-urlencoded": {"schema": {"type": "string"}}}},
            "responses": {}
        }}}
    });
    let ws = import_openapi(&v).expect("openapi import");
    let req = ws
        .iter()
        .flat_map(|w| w.items.iter())
        .find_map(|i| i.req())
        .expect("the POST request");
    assert!(req.body_form.is_empty(), "{:?}", req.body_form);
}
