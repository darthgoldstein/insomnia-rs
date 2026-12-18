use super::{base64, base64_decode, host_matches, host_of, json_filter, pct_encode, status_text, tag_args};

#[test]
fn base64_round_trips_all_padding_lengths() {
    for input in [&b""[..], b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar"] {
        let enc = base64(input);
        assert_eq!(base64_decode(&enc).as_deref(), Some(input), "input {input:?}");
    }
    assert_eq!(base64("foobar".as_bytes()), "Zm9vYmFy");
    assert_eq!(base64_decode("!!!"), None);
}

#[test]
fn pct_encode_keeps_unreserved_and_encodes_the_rest() {
    assert_eq!(pct_encode("abc-_.~XYZ019"), "abc-_.~XYZ019");
    assert_eq!(pct_encode("a b/é"), "a%20b%2F%C3%A9");
}

#[test]
fn status_text_covers_known_and_unknown_codes() {
    assert_eq!(status_text(200), "OK");
    assert_eq!(status_text(404), "Not Found");
    assert_eq!(status_text(999), "");
}

#[test]
fn host_helpers_handle_ports_and_wildcards() {
    // host_of keeps the port; host_matches accepts an optional port in the pattern.
    assert_eq!(host_of("https://api.example.com:8443/x?y=1"), "api.example.com:8443");
    assert!(host_matches("*.example.com", "api.example.com"));
    assert!(host_matches("example.com", "example.com"));
    assert!(!host_matches("*.example.com", "evil.com"));
}

#[test]
fn json_filter_reports_bad_paths_and_bad_json() {
    assert!(json_filter("{\"a\":1}", "$.a").is_ok());
    assert!(json_filter("{\"a\":1}", "a").is_err(), "paths must start with $ or .");
    assert!(json_filter("not json", "a").is_err());
    assert!(json_filter("{\"a\":1}", "[[[").is_err());
}

#[test]
fn tag_args_splits_quoted_and_bare_arguments() {
    assert_eq!(tag_args("'a,b' c,d"), vec!["a,b c".to_string(), "d".to_string()]);
    // Empty input yields one empty argument; callers check for empty args before calling this.
    assert_eq!(tag_args(""), vec![String::new()]);
}
