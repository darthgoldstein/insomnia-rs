use super::*;
use serde_json::json;

#[test]
fn every_body_kind_names_its_content_type_and_language() {
    let cases = [
        (BodyKind::None, None, "plaintext"),
        (BodyKind::Json, Some("application/json"), "json"),
        (BodyKind::Graphql, Some("application/json"), "json"),
        (
            BodyKind::FormUrlEncoded,
            Some("application/x-www-form-urlencoded"),
            "plaintext",
        ),
        (BodyKind::Multipart, Some("multipart/form-data"), "plaintext"),
        (BodyKind::Xml, Some("application/xml"), "html"),
        (BodyKind::Yaml, Some("application/yaml"), "yaml"),
        (BodyKind::Text, Some("text/plain"), "plaintext"),
    ];
    for (kind, content_type, language) in cases {
        assert_eq!(kind.content_type(), content_type, "{kind:?}");
        assert_eq!(kind.language(), language, "{kind:?}");
    }
}

#[test]
fn variables_resolve_nested_paths_and_leave_unknown_ones_alone() {
    let env = json!({
        "a": {"b": ["x", {"c": 5}]},
        "n": null,
        "t": true,
        "s": "str"
    });
    assert_eq!(interpolate("{{ a.b.0 }}", &env), "x");
    assert_eq!(interpolate("{{ a.b.1.c }}", &env), "5");
    assert_eq!(interpolate("{{ _.s }}", &env), "str");
    assert_eq!(interpolate("{{ n }}", &env), "");
    assert_eq!(interpolate("{{ t }}", &env), "true");
    assert_eq!(interpolate("{{ a..b }}", &env), "{{ a..b }}");
    assert_eq!(interpolate("{{ a.b.x }}", &env), "{{ a.b.x }}");
    assert_eq!(interpolate("{{ a.b.9 }}", &env), "{{ a.b.9 }}");
    assert_eq!(interpolate("{{ s.q }}", &env), "{{ s.q }}");
}

#[test]
fn unclosed_placeholders_are_kept_verbatim() {
    let env = json!({"s": "str"});
    assert_eq!(interpolate("abc {{ s", &env), "abc {{ s");
    assert_eq!(interpolate("abc {% timestamp", &env), "abc {% timestamp");
}

#[test]
fn tags_and_variables_interleave_in_either_order() {
    let env = json!({"s": "str"});
    let out = interpolate("{% timestamp %}|{{ s }}", &env);
    let (stamp, rest) = out.split_once('|').expect("separator kept");
    assert!(stamp.parse::<u64>().is_ok(), "{stamp}");
    assert_eq!(rest, "str");
    let out = interpolate("{{ s }}|{% timestamp %}", &env);
    let (first, stamp) = out.split_once('|').expect("separator kept");
    assert_eq!(first, "str");
    assert!(stamp.parse::<u64>().is_ok(), "{stamp}");
}

#[test]
fn built_in_tags_produce_their_formats() {
    let env = json!({});
    let millis = interpolate("{% now 'millis' %}", &env);
    assert!(millis.parse::<u128>().is_ok_and(|m| m > 1_000_000_000_000), "{millis}");
    let unix = interpolate("{% now 'unix' %}", &env);
    assert!(unix.parse::<u64>().is_ok_and(|s| s > 1_000_000_000), "{unix}");
    let iso = interpolate("{% now %}", &env);
    assert!(iso.contains('T') && iso.ends_with('Z'), "{iso}");
    assert_eq!(interpolate("{% uuid 'v4' %}", &env).len(), 36);
    assert_eq!(interpolate("{% nope %}", &env), "{% nope %}");
    assert_eq!(interpolate("{%  %}", &env), "{%  %}");
}

#[test]
fn merged_env_ignores_unparsable_sources() {
    let merged = merged_env("not json", Some("{\"k\":1}"));
    assert_eq!(merged, json!({"k": 1}));
    let merged = merged_env("[1,2]", None);
    assert_eq!(merged, json!({}));
}
