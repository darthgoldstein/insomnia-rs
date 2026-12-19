//! Property-based tests: invariants that must hold for generated inputs, not just the hand-picked cases.
//!
//! The parsers and template engine take untrusted text (imported files, URLs, user-typed
//! variables), so the first property for each is "never panics"; the rest pin down behaviour.

use crate::http::{build_url, from_curl, host_matches, json_filter};
use crate::io::import_any;
use crate::mock::path_matches;
use crate::model::{Pair, RequestData, interpolate, merged_env};
use proptest::prelude::*;
use serde_json::json;

/// Arbitrary text, biased toward the characters the parsers and template engine care about.
fn messy() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just("{{".to_string()),
            Just("}}".to_string()),
            Just("{%".to_string()),
            Just("%}".to_string()),
            Just("\"".to_string()),
            Just("'".to_string()),
            Just("\\".to_string()),
            Just("/".to_string()),
            Just(":".to_string()),
            Just("?".to_string()),
            Just("&".to_string()),
            Just(" ".to_string()),
            Just("é".to_string()),
            Just("🙂".to_string()),
            "[ -~]{0,6}",
        ],
        0..24,
    )
    .prop_map(|parts| parts.concat())
}

fn ident() -> impl Strategy<Value = String> {
    "[a-z][a-z0-9]{0,7}"
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn interpolate_never_panics(input in messy(), key in ident(), value in "[a-z0-9]{0,8}") {
        let env = json!({ key: value });
        let _ = interpolate(&input, &env);
    }

    #[test]
    fn text_without_markers_is_returned_unchanged(input in "[^{%]*") {
        prop_assert_eq!(interpolate(&input, &json!({"a": "b"})), input);
    }

    #[test]
    fn a_defined_variable_is_replaced_by_its_value(
        prefix in "[a-z/.:]{0,10}",
        key in ident(),
        value in "[a-z0-9]{1,8}",
        suffix in "[a-z/.:]{0,10}",
    ) {
        let env = json!({ key.clone(): value.clone() });
        let out = interpolate(&format!("{prefix}{{{{ {key} }}}}{suffix}"), &env);
        prop_assert_eq!(out, format!("{prefix}{value}{suffix}"));
    }

    #[test]
    fn an_unknown_variable_is_left_exactly_as_written(key in ident(), other in ident()) {
        prop_assume!(key != other);
        let env = json!({ other: "v" });
        let text = format!("x{{{{ {key} }}}}y");
        prop_assert_eq!(interpolate(&text, &env), text);
    }

    #[test]
    fn sub_environment_wins_over_base(key in ident(), base in "[a-z]{1,6}", sub in "[a-z]{1,6}") {
        let base_json = json!({ key.clone(): base }).to_string();
        let sub_json = json!({ key.clone(): sub.clone() }).to_string();
        let env = merged_env(&base_json, Some(&sub_json));
        prop_assert_eq!(env[&key].as_str(), Some(sub.as_str()));
    }

    #[test]
    fn json_filter_never_panics(text in messy(), path in messy()) {
        let _ = json_filter(&text, &path);
    }

    #[test]
    fn host_matches_itself(host in "[a-z]{1,8}(\\.[a-z]{1,8}){0,3}") {
        prop_assert!(host_matches(&host, &host));
    }

    #[test]
    fn a_wildcard_pattern_matches_every_host(host in messy()) {
        prop_assert!(host_matches("*", &host));
    }

    #[test]
    fn a_path_matches_itself(segments in proptest::collection::vec("[a-z0-9]{1,6}", 1..5)) {
        let path = format!("/{}", segments.join("/"));
        prop_assert!(path_matches(&path, &path));
    }

    #[test]
    fn a_param_segment_matches_any_value(
        segments in proptest::collection::vec("[a-z0-9]{1,6}", 1..5),
        at in 0usize..4,
        value in "[a-z0-9]{1,6}",
    ) {
        let at = at % segments.len();
        let mut pattern = segments.clone();
        pattern[at] = format!(":p{at}");
        let mut path = segments.clone();
        path[at] = value;
        let pattern_path = format!("/{}", pattern.join("/"));
        let request_path = format!("/{}", path.join("/"));
        prop_assert!(path_matches(&pattern_path, &request_path));
    }

    #[test]
    fn a_path_with_an_extra_segment_does_not_match(segments in proptest::collection::vec("[a-z0-9]{1,6}", 1..5)) {
        let pattern = format!("/{}", segments.join("/"));
        let longer = format!("{pattern}/extra");
        prop_assert!(!path_matches(&pattern, &longer));
    }

    #[test]
    fn curl_import_never_panics(input in messy()) {
        let _ = from_curl(&format!("curl {input}"));
    }

    #[test]
    fn curl_import_keeps_the_url(host in "[a-z]{1,8}", path in "[a-z0-9]{0,8}") {
        let url = format!("https://{host}.test/{path}");
        let req = from_curl(&format!("curl '{url}'")).expect("curl with a url imports");
        prop_assert_eq!(req.url, url);
    }

    #[test]
    fn importers_never_panic_on_arbitrary_text(input in messy()) {
        let _ = import_any(&input);
    }

    #[test]
    fn enabled_query_params_appear_in_the_url(
        name in "zq[a-z]{1,6}",
        value in "[a-z0-9]{0,6}",
    ) {
        let req = RequestData {
            url: "https://a.test/items".into(),
            params: vec![Pair {
                id: "p".into(),
                name: name.clone(),
                value: value.clone(),
                enabled: true,
                description: String::new(),
            }],
            ..RequestData::default()
        };
        let url = build_url(&req, &json!({}));
        prop_assert!(url.contains(&format!("{name}={value}")), "url was {url}");
    }

    #[test]
    fn disabled_query_params_are_left_out(name in "zq[a-z]{1,6}", value in "[a-z0-9]{0,6}") {
        let req = RequestData {
            url: "https://a.test/items".into(),
            params: vec![Pair {
                id: "p".into(),
                name: name.clone(),
                value,
                enabled: false,
                description: String::new(),
            }],
            ..RequestData::default()
        };
        let url = build_url(&req, &json!({}));
        prop_assert!(!url.contains(&name), "url was {url}");
    }
}

mod round_trip {
    use super::*;
    use crate::io::export_workspace;
    use crate::model::{BodyKind, Item, ItemKind, Workspace, new_id};

    #[test]
    fn a_folder_ahead_of_the_request_is_skipped_when_reading_the_export_back() {
        let mut w = workspace_with(RequestData::default());
        w.items.insert(
            0,
            Item {
                id: new_id("fld"),
                parent: None,
                name: "Folder".into(),
                expanded: true,
                kind: ItemKind::Folder,
            },
        );
        let imported = import_any(&export_workspace(&w)).expect("own export imports");
        let found = imported[0].items.iter().find_map(|i| match &i.kind {
            ItemKind::Request(_) => Some(i.name.clone()),
            ItemKind::Folder => None,
        });
        assert_eq!(found.as_deref(), Some("Generated request"));
    }

    fn workspace_with(req: RequestData) -> Workspace {
        let mut w = Workspace::new("Generated");
        w.items.push(Item {
            id: new_id("req"),
            parent: None,
            name: "Generated request".into(),
            expanded: false,
            kind: ItemKind::Request(Box::new(req)),
        });
        w
    }

    fn method() -> impl Strategy<Value = String> {
        prop_oneof![Just("GET"), Just("POST"), Just("PUT"), Just("PATCH"), Just("DELETE")].prop_map(String::from)
    }

    fn header() -> impl Strategy<Value = (String, String)> {
        ("X-[a-z]{1,8}", "[a-zA-Z0-9 ._-]{0,16}").prop_map(|(n, v)| (n, v))
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        /// Exporting a generated request and importing the result keeps its method, URL,
        /// header order and body text.
        #[test]
        fn exported_requests_import_back_identically(
            method in method(),
            host in "[a-z]{1,8}",
            path in "[a-z0-9]{0,8}",
            headers in proptest::collection::vec(header(), 0..6),
            body in messy(),
        ) {
            let url = format!("https://{host}.test/{path}");
            let req = RequestData {
                method: method.clone(),
                url: url.clone(),
                headers: headers
                    .iter()
                    .enumerate()
                    .map(|(i, (n, v))| Pair {
                        id: format!("h{i}"),
                        name: n.clone(),
                        value: v.clone(),
                        enabled: true,
                        description: String::new(),
                    })
                    .collect(),
                body_kind: BodyKind::Text,
                body_text: body.clone(),
                ..RequestData::default()
            };
            let text = export_workspace(&workspace_with(req));
            let imported = import_any(&text).expect("own export imports");
            let back = imported[0]
                .items
                .iter()
                .find_map(|i| match &i.kind {
                    ItemKind::Request(r) => Some((**r).clone()),
                    ItemKind::Folder => None,
                })
                .expect("request survives");
            prop_assert_eq!(back.method, method);
            prop_assert_eq!(back.url, url);
            prop_assert_eq!(back.body_text, body);
            let got: Vec<(String, String)> = back.headers.iter().map(|p| (p.name.clone(), p.value.clone())).collect();
            prop_assert_eq!(got, headers);
        }
    }
}
