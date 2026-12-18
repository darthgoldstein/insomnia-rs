use crate::io::{import, import_any, import_har, import_openapi, import_postman};

#[test]
fn empty_and_garbage_input_is_an_error_not_a_panic() {
    assert!(import("").is_err());
    assert!(import("   ").is_err());
    assert!(import("{not json").is_err());
    assert!(import_any("").is_err());
    assert!(import_any("<<<>>>").is_err());
}

#[test]
fn unknown_json_shapes_are_rejected() {
    let v = serde_json::json!({"hello": "world"});
    assert!(import_postman(&v).is_err());
    assert!(import_har(&v).is_err());
    assert!(import_openapi(&v).is_err());
    assert!(import(&v.to_string()).is_err());
}

#[test]
fn empty_collections_import_without_requests() {
    let postman = serde_json::json!({"info": {"name": "empty"}, "item": []});
    let ws = import_postman(&postman).expect("postman import");
    assert_eq!(ws.len(), 1);
    assert!(ws[0].items.is_empty());

    let har = serde_json::json!({"log": {"entries": []}});
    let ws = import_har(&har).expect("har import");
    assert!(ws.iter().all(|w| w.items.iter().all(|i| i.req().is_none())));
}

#[test]
fn openapi_without_paths_produces_no_requests() {
    let v = serde_json::json!({"openapi": "3.0.0", "info": {"title": "t"}, "paths": {}});
    let ws = import_openapi(&v).expect("openapi import");
    assert!(ws.iter().all(|w| w.items.iter().all(|i| i.req().is_none())));
}

#[test]
fn a_wrong_type_inside_a_known_shape_does_not_panic() {
    // `item` should be an array; a string must be ignored rather than crash the importer.
    let v = serde_json::json!({"info": {"name": "x"}, "item": "oops"});
    let _ = import_postman(&v);
    let har = serde_json::json!({"log": {"entries": [42, null, "x"]}});
    let _ = import_har(&har);
}
