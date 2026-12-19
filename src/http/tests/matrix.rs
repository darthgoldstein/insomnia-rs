//! Request preparation and Digest matrix: every auth kind and body kind through `prepare`, Digest known
//! answers (RFC 2617 and RFC 7616), and the sender's gzip and timeout behaviour against a loopback server.

use super::*;
use crate::model::{Auth, AuthKind, BodyKind};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;

fn prepared(url: String) -> Prepared {
    Prepared {
        method: "GET".into(),
        url,
        headers: vec![],
        body: PreparedBody::None,
        digest: None,
        oauth: None,
    }
}

fn request_with(auth: Auth) -> RequestData {
    RequestData {
        method: "GET".into(),
        url: "https://api.test/items".into(),
        auth,
        ..RequestData::default()
    }
}

fn header<'a>(p: &'a Prepared, name: &str) -> Option<&'a str> {
    p.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

#[test]
fn no_authentication_adds_no_credentials() {
    let p = prepare(&request_with(Auth::default()), &json!({}));
    assert!(header(&p, "authorization").is_none());
    assert!(p.digest.is_none() && p.oauth.is_none());
}

#[test]
fn basic_auth_encodes_user_and_password() {
    let auth = Auth {
        kind: AuthKind::Basic,
        a: "user".into(),
        b: "pass".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(auth), &json!({}));
    assert_eq!(header(&p, "authorization"), Some("Basic dXNlcjpwYXNz"));
}

#[test]
fn basic_auth_resolves_environment_variables() {
    let auth = Auth {
        kind: AuthKind::Basic,
        a: "{{ _.user }}".into(),
        b: "{{ _.pw }}".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(auth), &json!({"user": "user", "pw": "pass"}));
    assert_eq!(header(&p, "authorization"), Some("Basic dXNlcjpwYXNz"));
}

#[test]
fn bearer_defaults_to_the_bearer_prefix_and_accepts_a_custom_one() {
    let bearer = Auth {
        kind: AuthKind::Bearer,
        b: "tok-1".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(bearer.clone()), &json!({}));
    assert_eq!(header(&p, "authorization"), Some("Bearer tok-1"));

    let custom = Auth {
        c: "Token".into(),
        ..bearer
    };
    let p = prepare(&request_with(custom), &json!({}));
    assert_eq!(header(&p, "authorization"), Some("Token tok-1"));
}

#[test]
fn an_api_key_in_a_header_is_sent_under_its_own_name() {
    let auth = Auth {
        kind: AuthKind::ApiKey,
        a: "X-Api-Key".into(),
        b: "k-42".into(),
        c: "header".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(auth), &json!({}));
    assert_eq!(header(&p, "x-api-key"), Some("k-42"));
    assert!(!p.url.contains("k-42"), "a header key does not appear in the URL");
}

#[test]
fn an_api_key_in_the_query_is_not_sent_as_a_header() {
    let auth = Auth {
        kind: AuthKind::ApiKey,
        a: "key".into(),
        b: "k-42".into(),
        c: "query".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(auth), &json!({}));
    assert!(header(&p, "key").is_none(), "no header with the key's name");
    assert!(
        p.headers.iter().all(|(_, v)| v != "k-42"),
        "the value is not in any header"
    );
}

#[test]
fn a_disabled_auth_adds_nothing_for_any_kind() {
    for kind in AuthKind::ALL {
        let auth = Auth {
            kind,
            a: "user".into(),
            b: "pass".into(),
            disabled: true,
            ..Auth::default()
        };
        let p = prepare(&request_with(auth), &json!({}));
        assert!(header(&p, "authorization").is_none(), "{kind:?}");
        assert!(p.digest.is_none() && p.oauth.is_none(), "{kind:?}");
    }
}

#[test]
fn digest_is_carried_to_the_sender_and_not_sent_up_front() {
    let auth = Auth {
        kind: AuthKind::Digest,
        a: "Mufasa".into(),
        b: "Circle Of Life".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(auth), &json!({}));
    assert_eq!(p.digest, Some(("Mufasa".into(), "Circle Of Life".into())));
    assert!(header(&p, "authorization").is_none());
}

#[test]
fn oauth2_defaults_to_client_credentials_and_keeps_the_password_grant() {
    let base = Auth {
        kind: AuthKind::OAuth2,
        a: "https://idp.test/token".into(),
        b: "client".into(),
        c: "secret".into(),
        d: "read".into(),
        ..Auth::default()
    };
    let p = prepare(&request_with(base.clone()), &json!({}));
    let o = p.oauth.expect("oauth request");
    assert_eq!(o[4], "client_credentials");
    assert_eq!(
        (o[0].as_str(), o[1].as_str(), o[2].as_str(), o[3].as_str()),
        ("https://idp.test/token", "client", "secret", "read")
    );

    let password = Auth {
        g: "password".into(),
        e: "alice".into(),
        f: "pw".into(),
        ..base
    };
    let o = prepare(&request_with(password), &json!({}))
        .oauth
        .expect("oauth request");
    assert_eq!(o[4], "password");
    assert_eq!((o[5].as_str(), o[6].as_str()), ("alice", "pw"));
}

#[test]
fn each_body_kind_sets_its_content_type_unless_one_is_already_set() {
    let cases = [
        (BodyKind::Json, Some("application/json")),
        (BodyKind::Graphql, Some("application/json")),
        (BodyKind::FormUrlEncoded, Some("application/x-www-form-urlencoded")),
        (BodyKind::Xml, Some("application/xml")),
        (BodyKind::Yaml, Some("application/yaml")),
        (BodyKind::Text, Some("text/plain")),
        (BodyKind::File, Some("application/octet-stream")),
        (BodyKind::None, None),
        // a multipart boundary is only known once the body is built, so prepare leaves it alone
        (BodyKind::Multipart, None),
    ];
    for (kind, expected) in cases {
        let req = RequestData {
            body_kind: kind,
            body_text: "{}".into(),
            ..request_with(Auth::default())
        };
        let p = prepare(&req, &json!({}));
        assert_eq!(header(&p, "content-type"), expected, "{kind:?}");

        let explicit = RequestData {
            headers: vec![Pair {
                id: "h".into(),
                name: "Content-Type".into(),
                value: "application/vnd.custom+json".into(),
                enabled: true,
                description: String::new(),
            }],
            ..req
        };
        let p = prepare(&explicit, &json!({}));
        assert_eq!(
            header(&p, "content-type"),
            Some("application/vnd.custom+json"),
            "{kind:?} keeps an explicit type"
        );
    }
}

#[test]
fn digest_sha256_matches_the_rfc_7616_example() {
    let r = crate::http::digest_response(
        "SHA-256",
        "Mufasa",
        "Circle of Life",
        "http-auth@example.org",
        "7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v",
        "GET",
        "/dir/index.html",
        "auth",
        "00000001",
        "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ",
    );
    assert_eq!(
        r.unwrap(),
        "753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1"
    );
}

/// The RFC 7616 example inputs, reused for each algorithm below. Expected values come from
/// Python's hashlib, independently of this code.
fn rfc7616_inputs(alg: &str) -> Result<String, String> {
    crate::http::digest_response(
        alg,
        "Mufasa",
        "Circle of Life",
        "http-auth@example.org",
        "7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v",
        "GET",
        "/dir/index.html",
        "auth",
        "00000001",
        "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ",
    )
}

#[test]
fn digest_sha512_256_matches_independent_computation() {
    assert_eq!(
        rfc7616_inputs("SHA-512-256").unwrap(),
        "430d05014cecc49cab6fbe03176d41a1da86cbfe24a16580e22aaad928d960d0"
    );
}

#[test]
fn digest_session_variants_fold_the_cnonce_into_ha1() {
    // Same inputs as the RFC example; only the `-sess` suffix differs.
    assert_eq!(
        rfc7616_inputs("SHA-256-sess").unwrap(),
        "2fd51b3a77ad75bad6afad6003e818d767133c46d9e2749e7f5232ae1ea3efd7"
    );
    assert_eq!(
        rfc7616_inputs("SHA-512-256-sess").unwrap(),
        "3f2a34f923c38b0fb26dce2fdfc2ce326c23cecf86fbb1444f3e51fbbc2cb92e"
    );
    assert_ne!(
        rfc7616_inputs("SHA-256").unwrap(),
        rfc7616_inputs("SHA-256-sess").unwrap()
    );
}

#[test]
fn digest_algorithm_names_are_case_insensitive() {
    use crate::http::auth::{DigestHash, parse_algorithm};
    assert_eq!(parse_algorithm("md5"), Some((DigestHash::Md5, false)));
    assert_eq!(
        parse_algorithm(" sha-512-256-SESS "),
        Some((DigestHash::Sha512_256, true))
    );
    assert_eq!(parse_algorithm("SHA-1"), None);
    assert_eq!(parse_algorithm("MD5-sess-x"), None);
}

#[test]
fn digest_refuses_an_unsupported_algorithm_instead_of_using_md5() {
    let err = crate::http::digest_response("SHA-1", "u", "p", "r", "n", "GET", "/", "", "", "").unwrap_err();
    assert_eq!(err, "Digest algorithm SHA-1 is not supported");
    let err = crate::http::digest_header(
        "Digest realm=\"r\", nonce=\"n\", algorithm=SHA-1",
        "u",
        "p",
        "GET",
        "https://h.test/",
    )
    .unwrap_err();
    assert_eq!(err, "Digest algorithm SHA-1 is not supported");
}

#[test]
fn digest_refuses_qop_it_cannot_answer() {
    let err = crate::http::digest_header(
        "Digest realm=\"r\", nonce=\"n\", qop=\"auth-int\"",
        "u",
        "p",
        "GET",
        "https://h.test/",
    )
    .unwrap_err();
    assert_eq!(err, "Digest qop auth-int is not supported");
}

#[test]
fn digest_without_qop_uses_the_older_formula() {
    let r = crate::http::digest_response(
        "MD5",
        "Mufasa",
        "Circle Of Life",
        "testrealm@host.com",
        "dcd98b7102dd2f0e8b11d0f600bfb0c093",
        "GET",
        "/dir/index.html",
        "",
        "",
        "",
    );
    assert_eq!(r.unwrap(), "670fd8c2df070c60b045671b8b24ff02");
}

#[test]
fn digest_header_is_consistent_with_its_own_parameters() {
    let challenge = "Digest realm=\"testrealm@host.com\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", qop=\"auth,auth-int\", algorithm=MD5, opaque=\"o-1\"";
    let header = crate::http::digest_header(
        challenge,
        "Mufasa",
        "Circle Of Life",
        "GET",
        "https://h.test/dir/index.html?x=1",
    )
    .expect("challenge is usable");
    // Values are quoted (`uri="/x"`) or bare (`qop=auth`); a bare value ends at the next comma.
    let field = |name: &str| {
        let key = format!("{name}=");
        let start = header.find(&key).expect("field present") + key.len();
        let rest = &header[start..];
        if let Some(quoted) = rest.strip_prefix('"') {
            quoted[..quoted.find('"').expect("closing quote")].to_string()
        } else {
            rest[..rest.find(',').unwrap_or(rest.len())].to_string()
        }
    };
    assert_eq!(
        field("uri"),
        "/dir/index.html?x=1",
        "the request target, query included"
    );
    assert_eq!(field("qop"), "auth", "auth is preferred when offered");
    assert_eq!(field("nc"), "00000001");
    assert_eq!(field("opaque"), "o-1");
    let cnonce = field("cnonce");
    let expected = crate::http::digest_response(
        "MD5",
        "Mufasa",
        "Circle Of Life",
        "testrealm@host.com",
        "dcd98b7102dd2f0e8b11d0f600bfb0c093",
        "GET",
        "/dir/index.html?x=1",
        "auth",
        "00000001",
        &cnonce,
    )
    .unwrap();
    assert_eq!(field("response"), expected);
}

#[test]
fn digest_header_needs_a_realm_and_a_nonce() {
    let no_nonce = crate::http::digest_header("Digest realm=\"r\"", "u", "p", "GET", "https://h.test/");
    assert_eq!(no_nonce.unwrap_err(), "Server sent no usable Digest challenge");
    let no_realm = crate::http::digest_header("Digest nonce=\"n\"", "u", "p", "GET", "https://h.test/");
    assert_eq!(no_realm.unwrap_err(), "Server sent no usable Digest challenge");
}

/// Serve one canned response with raw bytes, then hand back the base URL.
fn serve_bytes(response: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            let _ = s.write_all(&response);
        }
    });
    format!("http://{addr}")
}

#[test]
fn gzip_responses_are_decoded_for_the_caller() {
    use flate2::Compression;
    use flate2::write::GzEncoder;
    let plain = "compressed hello ".repeat(50);
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(plain.as_bytes()).expect("compress");
    let gz = enc.finish().expect("finish");
    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        gz.len()
    )
    .into_bytes();
    response.extend_from_slice(&gz);
    let base = serve_bytes(response);
    let res = send(
        prepared(format!("{base}/z")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    assert_eq!(res.error, None, "{res:?}");
    assert_eq!(res.body, plain.as_bytes(), "the caller gets the decoded body");
}

#[test]
fn a_server_slower_than_the_timeout_is_reported_as_an_error() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf);
            // Hold the response back well past the client's timeout.
            std::thread::sleep(Duration::from_millis(2500));
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi");
        }
    });
    let settings = Settings {
        timeout_secs: 1,
        ..Settings::default()
    };
    let started = std::time::Instant::now();
    let res = send(
        prepared(format!("http://{addr}/slow")),
        &settings,
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    assert!(res.error.is_some(), "a timed-out request is an error: {res:?}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the client gave up at its own timeout"
    );
    assert_eq!(res.status, 0, "no status is reported");
}
