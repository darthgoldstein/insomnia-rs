//! Every supported format through `import_any` (what the app calls): a valid minimal document imports one
//! request; truncated and empty input is refused with an error rather than a panic.

use super::*;

/// (format, minimal valid document)
fn documents() -> Vec<(&'static str, String)> {
    vec![
        (
            "Insomnia v4",
            r#"{"_type":"export","__export_format":4,"resources":[
                {"_id":"wrk_1","_type":"workspace","name":"W"},
                {"_id":"req_1","_type":"request","parentId":"wrk_1","name":"R","method":"GET","url":"https://a.test/x"}]}"#
                .to_string(),
        ),
        (
            "Postman v2.1",
            r#"{"info":{"name":"P","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
                "item":[{"name":"R","request":{"method":"GET","url":"https://a.test/x"}}]}"#
                .to_string(),
        ),
        (
            "HAR",
            r#"{"log":{"entries":[{"request":{"method":"GET","url":"https://a.test/x","headers":[],"queryString":[]}}]}}"#
                .to_string(),
        ),
        (
            "OpenAPI 3",
            r#"{"openapi":"3.0.0","info":{"title":"A","version":"1"},"servers":[{"url":"https://a.test"}],
                "paths":{"/x":{"get":{"responses":{"200":{"description":"ok"}}}}}}"#
                .to_string(),
        ),
        ("cURL", "curl https://a.test/x".to_string()),
    ]
}

fn request_count(ws: &[Workspace]) -> usize {
    ws.iter()
        .flat_map(|w| w.items.iter())
        .filter(|i| matches!(i.kind, crate::model::ItemKind::Request(_)))
        .count()
}

#[test]
fn every_format_imports_its_minimal_document() {
    for (format, text) in documents() {
        let ws = import_any(&text).unwrap_or_else(|e| panic!("{format}: {e}"));
        assert!(request_count(&ws) >= 1, "{format} produced a request");
    }
}

#[test]
fn every_format_refuses_truncated_input_without_panicking() {
    for (format, text) in documents() {
        if format == "cURL" {
            continue; // a cURL command has no structure to truncate
        }
        for cut in [1, text.len() / 3, text.len() / 2, text.len() - 2] {
            let head = &text[..cut];
            // Some prefixes are still valid documents for a lenient parser; the requirement is no panic.
            let _ = import_any(head);
        }
        let half = &text[..text.len() / 2];
        assert!(import_any(half).is_err(), "{format}: a half document is refused");
    }
}

#[test]
fn empty_and_unrecognised_input_is_refused() {
    for text in ["", "   ", "{}", "[]", "null", "42", "\"just a string\""] {
        assert!(import_any(text).is_err(), "refused: {text:?}");
    }
}

#[test]
fn a_curl_command_without_a_url_imports_as_an_empty_request() {
    // Deliberate: the request is kept so the user can fill in the URL, and it is named "curl request".
    let ws = import_any("curl -H 'x: y'").expect("imports");
    let item = &ws[0].items[0];
    assert_eq!(item.name, "curl request");
    let crate::model::ItemKind::Request(r) = &item.kind else {
        panic!("a request")
    };
    assert!(r.url.is_empty());
    assert_eq!(r.headers[0].name, "x");
}
