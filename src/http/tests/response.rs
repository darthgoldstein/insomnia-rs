use super::*;

fn resp(ct: &str, body: &[u8]) -> Response {
    Response {
        headers: vec![("Content-Type".into(), ct.into())],
        body: body.to_vec(),
        ..Default::default()
    }
}

#[test]
fn every_listed_status_has_a_reason_and_unknown_codes_fall_back() {
    for code in [
        100, 101, 200, 201, 202, 204, 206, 301, 302, 303, 304, 307, 308, 400, 401, 403, 404, 405, 408, 409, 410, 415,
        418, 422, 429, 500, 501, 502, 503, 504,
    ] {
        assert_ne!(status_text(code), "", "code {code}");
    }
    assert_eq!(status_text(200), "OK");
    assert_eq!(status_text(799), "");
}

#[test]
fn image_formats_are_recognised_and_others_are_not() {
    use gpui::ImageFormat;
    assert_eq!(resp("image/png", b"").image_format(), Some(ImageFormat::Png));
    assert_eq!(resp("image/jpeg", b"").image_format(), Some(ImageFormat::Jpeg));
    assert_eq!(resp("image/jpg", b"").image_format(), Some(ImageFormat::Jpeg));
    assert_eq!(resp("image/gif", b"").image_format(), Some(ImageFormat::Gif));
    assert_eq!(resp("image/webp", b"").image_format(), Some(ImageFormat::Webp));
    assert_eq!(resp("image/svg+xml", b"").image_format(), Some(ImageFormat::Svg));
    assert_eq!(resp("image/bmp", b"").image_format(), Some(ImageFormat::Bmp));
    assert_eq!(resp("text/plain", b"").image_format(), None);
}

#[test]
fn language_and_pretty_follow_the_content_type() {
    assert_eq!(resp("application/json", b"").language(), "json");
    assert_eq!(resp("text/html", b"").language(), "html");
    assert_eq!(resp("application/xml", b"").language(), "html");
    assert_eq!(resp("application/yaml", b"").language(), "yaml");
    assert_eq!(resp("text/plain", b"").language(), "plaintext");

    let pretty = resp("application/json", br#"{"a":[1,2]}"#).pretty();
    assert!(pretty.contains('\n'), "{pretty}");
    // Looks like JSON by its first character but does not parse: returned unchanged.
    assert_eq!(resp("text/plain", b"{not json").pretty(), "{not json");
    assert_eq!(resp("text/plain", b"plain").pretty(), "plain");
    assert!(resp("application/json", b"").is_json());
    assert!(!resp("text/plain", b"").is_json());
    assert_eq!(resp("Application/JSON", b"x").content_type(), "application/json");
    assert_eq!(Response::default().content_type(), "");
}
