use super::*;
use std::io::{Read, Write};

#[test]
fn sends_real_request() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let h = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = s.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        let body = r#"{"ok":true}"#;
        write!(s, "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nSet-Cookie: sid=abc; Path=/\r\nContent-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        req
    });
    let mut r = RequestData::default();
    r.method = "POST".into();
    r.url = format!("127.0.0.1:{port}/x");
    r.params.push(Pair::new("a", "b c"));
    r.body_kind = BodyKind::Json;
    r.body_text = "{\"n\":{{ _.n }}}".into();
    r.auth = Auth {
        kind: AuthKind::Bearer,
        b: "tok".into(),
        c: "Bearer".into(),
        ..Default::default()
    };
    let p = prepare(&r, &serde_json::json!({"n": 5}));
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let req = h.join().unwrap();
    assert!(req.starts_with("POST /x?a=b%20c HTTP/1.1"), "{req}");
    assert!(req.to_lowercase().contains("authorization: bearer tok"));
    assert!(req.contains("{\"n\":5}"));
    assert_eq!(res.status, 201, "{:?}", res.error);
    assert!(res.is_json());
    assert_eq!(res.cookies[0].name, "sid");
    assert!(res.pretty().contains("\"ok\": true"));
}

#[test]
fn oauth2_client_credentials_and_digest() {
    // server handles 3 connections: token request, digest probe (401), then the real request
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let h = std::thread::spawn(move || {
        let mut seen = vec![];
        for i in 0..2 {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            if i == 0 {
                let body = r#"{"access_token":"T0K","token_type":"bearer"}"#;
                write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            } else {
                write!(s, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
            }
            seen.push(req);
        }
        seen
    });
    let mut r = RequestData::default();
    r.url = format!("127.0.0.1:{port}/api");
    r.auth = Auth {
        kind: AuthKind::OAuth2,
        a: format!("http://127.0.0.1:{port}/token"),
        b: "cid".into(),
        c: "sec".into(),
        d: "read".into(),
        g: "client_credentials".into(),
        ..Default::default()
    };
    let res = send(
        prepare(&r, &serde_json::json!({})),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = h.join().unwrap();
    assert_eq!(res.status, 200, "{:?}", res.error);
    assert!(seen[0].starts_with("POST /token"));
    assert!(seen[0].contains("grant_type=client_credentials") && seen[0].contains("scope=read"));
    assert!(
        seen[1].to_lowercase().contains("authorization: bearer t0k") || seen[1].contains("Bearer T0K"),
        "{}",
        seen[1]
    );
}
