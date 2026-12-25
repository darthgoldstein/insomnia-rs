use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;

/// One-shot loopback HTTP server: answers each canned response in order, closing every connection, and
/// returns the raw requests it saw.
pub(super) fn serve(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for reply in responses {
            let Ok((mut stream, _)) = listener.accept() else { break };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut buf = Vec::new();
            let mut chunk = [0u8; 1024];
            loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..end]).to_lowercase();
                    let len = head
                        .lines()
                        .find_map(|l| {
                            l.strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + len {
                        break;
                    }
                }
            }
            seen.push(String::from_utf8_lossy(&buf).to_string());
            let _ = stream.write_all(reply.as_bytes());
            let _ = stream.flush();
        }
        seen
    });
    (format!("http://{addr}"), handle)
}

pub(super) fn ok(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub(super) fn prepared(url: String) -> Prepared {
    Prepared {
        method: "GET".into(),
        url,
        headers: vec![],
        body: PreparedBody::None,
        digest: None,
        oauth: None,
    }
}

pub(super) fn timeline_has(res: &Response, needle: &str) -> bool {
    res.timeline.iter().any(|(_, t)| t.contains(needle))
}

#[test]
fn get_collects_status_headers_body_cookies_and_timeline() {
    let (base, server) = serve(vec![
        "HTTP/1.1 200 OK\r\nSet-Cookie: sid=abc; Path=/x; Domain=.127.0.0.1\r\nX-A: b\r\nContent-Length: 2\r\nConnection: close\r\n\r\nhi".into(),
    ]);
    let res = send(
        prepared(format!("{base}/hello")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = server.join().expect("server");
    assert_eq!(res.error, None);
    assert_eq!(res.status, 200);
    assert_eq!(res.status_text, "OK");
    assert_eq!(res.body, b"hi");
    assert_eq!(res.size, 2);
    assert!(res.headers.iter().any(|(k, v)| k == "x-a" && v == "b"));
    let c = &res.cookies[0];
    assert_eq!(
        (c.name.as_str(), c.value.as_str(), c.path.as_str()),
        ("sid", "abc", "/x")
    );
    assert!(timeline_has(&res, "HTTP/1.1 200 OK"));
    assert!(timeline_has(&res, "Received 2 bytes"));
    assert!(seen[0].starts_with("GET /hello"));
}

#[test]
fn stored_cookies_are_sent_and_an_explicit_cookie_header_wins() {
    let jar = vec![Cookie {
        domain: "127.0.0.1".into(),
        path: "/".into(),
        name: "a".into(),
        value: "1".into(),
    }];
    let (base, server) = serve(vec![ok(""), ok("")]);
    let _ = send(
        prepared(format!("{base}/")),
        &Settings::default(),
        jar.clone(),
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let mut own = prepared(format!("{base}/"));
    own.headers.push(("Cookie".into(), "mine=1".into()));
    let _ = send(
        own,
        &Settings::default(),
        jar,
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = server.join().expect("server");
    assert!(seen[0].to_lowercase().contains("cookie: a=1"), "{}", seen[0]);
    assert!(!seen[1].to_lowercase().contains("a=1"));
}

#[test]
fn cookies_are_not_sent_when_disabled() {
    let jar = vec![Cookie {
        domain: "127.0.0.1".into(),
        path: "/".into(),
        name: "a".into(),
        value: "1".into(),
    }];
    let (base, server) = serve(vec![ok("")]);
    let settings = Settings {
        send_cookies: false,
        ..Settings::default()
    };
    let _ = send(
        prepared(format!("{base}/")),
        &settings,
        jar,
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = server.join().expect("server");
    assert!(!seen[0].to_lowercase().contains("cookie:"));
}

#[test]
fn request_bodies_are_sent_in_each_form() {
    let dir = std::env::temp_dir().join(format!("insomnia-rs-send-{}", new_id("t")));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("upload.txt");
    std::fs::write(&file, "FILECONTENT").expect("write");

    // Four requests reach the server: the unreadable-file case fails before sending anything.
    let (base, server) = serve(vec![ok(""), ok(""), ok(""), ok("")]);
    let mut raw = prepared(format!("{base}/raw"));
    raw.method = "POST".into();
    raw.body = PreparedBody::Raw("payload".into());
    let _ = send(
        raw,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );

    let mut form = prepared(format!("{base}/form"));
    form.method = "POST".into();
    form.body = PreparedBody::Form(vec![("a b".into(), "c&d".into())]);
    let _ = send(
        form,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );

    let mut multi = prepared(format!("{base}/multi"));
    multi.method = "POST".into();
    multi.body = PreparedBody::Multipart(vec![
        ("title".into(), "hello".into()),
        ("file".into(), format!("@{}", file.display())),
    ]);
    let _ = send(
        multi,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );

    let mut missing = prepared(format!("{base}/missing"));
    missing.method = "POST".into();
    missing.body = PreparedBody::Multipart(vec![("file".into(), "@/no/such/file".into())]);
    let res = send(
        missing,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    assert!(res.error.unwrap_or_default().contains("Could not read file"));

    let mut bad_method = prepared(format!("{base}/odd"));
    bad_method.method = "BAD METHOD".into();
    let _ = send(
        bad_method,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );

    let seen = server.join().expect("server");
    assert!(seen[0].contains("payload"));
    assert!(
        seen[1].contains("a+b=c%26d") || seen[1].contains("a%20b=c%26d"),
        "{}",
        seen[1]
    );
    assert!(seen[2].contains("FILECONTENT") && seen[2].contains("hello"));
    crate::test_util::remove_tree(&dir);
}

#[test]
fn redirects_are_followed_only_when_asked() {
    let (base, server) = serve(vec![
        "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        ok("done"),
    ]);
    let res = send(
        prepared(format!("{base}/start")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert_eq!(res.status, 200);
    assert!(res.url.ends_with("/final"));

    let (base, server) = serve(vec![
        "HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
    ]);
    let res = send(
        prepared(format!("{base}/start")),
        &Settings::default(),
        vec![],
        false,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert_eq!(res.status, 302);
}

#[test]
fn connection_failures_are_reported_in_the_timeline() {
    let res = send(
        prepared("http://127.0.0.1:1/".into()),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    assert!(res.error.is_some());
    assert!(timeline_has(&res, "Error:"));
}

#[test]
fn proxy_settings_are_applied_or_reported() {
    let mut settings = Settings {
        proxy: "http://127.0.0.1:9".into(),
        no_proxy: "127.0.0.1".into(),
        ..Settings::default()
    };
    let (base, server) = serve(vec![ok("")]);
    let res = send(
        prepared(format!("{base}/")),
        &settings,
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert!(timeline_has(&res, "Using proxy http://127.0.0.1:9"));

    settings.proxy = "::not a proxy::".into();
    settings.no_proxy = String::new();
    let res = send(
        prepared("http://127.0.0.1:1/".into()),
        &settings,
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    assert!(timeline_has(&res, "Ignoring invalid proxy"));
}

#[test]
fn missing_certificates_are_reported_not_fatal() {
    let tls = Tls {
        ca: "/no/such/ca.pem".into(),
        client: Some(crate::tls::ClientFiles::new("/no/such/cert.pem", "/no/such/key.pem")),
        skip_verify: false,
    };
    let res = send(
        prepared("http://127.0.0.1:1/".into()),
        &Settings::default(),
        vec![],
        true,
        tls,
        &crate::platform::testing::Recorder::default(),
    );
    assert!(timeline_has(&res, "Could not load CA certificate"));
    assert!(timeline_has(&res, "Could not load client certificate"));
}

#[test]
fn digest_challenge_is_answered_once() {
    let (base, server) = serve(vec![
        "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"r\", nonce=\"n\", qop=\"auth\", algorithm=MD5\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        ok("secret"),
    ]);
    let mut p = prepared(format!("{base}/d"));
    p.digest = Some(("user".into(), "pw".into()));
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = server.join().expect("server");
    assert_eq!(res.status, 200);
    assert!(timeline_has(&res, "Answering Digest"));
    assert!(seen[1].to_lowercase().contains("authorization: digest"));
}

#[test]
fn digest_without_a_usable_challenge_is_reported() {
    let (base, server) = serve(vec![
        "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"r\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
        ok(""),
    ]);
    let mut p = prepared(format!("{base}/d"));
    p.digest = Some(("user".into(), "pw".into()));
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert!(timeline_has(&res, "no usable Digest challenge"));
}

#[test]
fn digest_is_skipped_when_the_server_does_not_ask() {
    let (base, server) = serve(vec![ok(""), ok("")]);
    let mut p = prepared(format!("{base}/d"));
    p.digest = Some(("user".into(), "pw".into()));
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert!(timeline_has(&res, "did not ask for Digest"));
}

#[test]
fn oauth_password_grant_adds_a_bearer_token() {
    let token = "{\"access_token\":\"tok123\"}";
    let (base, server) = serve(vec![ok(token), ok("api")]);
    let mut p = prepared(format!("{base}/api"));
    p.oauth = Some([
        format!("{base}/token"),
        "cid".into(),
        "csec".into(),
        "read".into(),
        "password".into(),
        "user".into(),
        "pw".into(),
    ]);
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = server.join().expect("server");
    assert_eq!(res.error, None);
    assert!(seen[0].contains("grant_type=password"));
    assert!(
        seen[1].to_lowercase().contains("authorization: bearer tok123"),
        "{}",
        seen[1]
    );
}

#[test]
fn oauth_failures_are_reported() {
    let oauth = |base: &str| {
        let mut p = prepared(format!("{base}/api"));
        p.oauth = Some([
            format!("{base}/token"),
            "cid".into(),
            "csec".into(),
            String::new(),
            "client_credentials".into(),
            String::new(),
            String::new(),
        ]);
        p
    };
    let (base, server) = serve(vec![
        "HTTP/1.1 400 Bad Request\r\nContent-Length: 3\r\nConnection: close\r\n\r\nnop".into(),
    ]);
    let res = send(
        oauth(&base),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert!(res.error.unwrap_or_default().contains("token endpoint returned 400"));

    let (base, server) = serve(vec![ok("{\"other\":1}")]);
    let res = send(
        oauth(&base),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let _ = server.join();
    assert!(res.error.unwrap_or_default().contains("no access_token"));
}

#[test]
fn a_file_body_is_streamed_from_disk_and_a_missing_file_is_an_error() {
    let path = std::env::temp_dir().join(format!("insomnia-file-body-{}.bin", std::process::id()));
    std::fs::write(&path, b"\x00\x01bytes").expect("write fixture");
    let file = path.display().to_string();
    let (base, server) = serve(vec![ok("")]);
    let mut p = prepared(format!("{base}/up"));
    p.method = "PUT".into();
    p.body = PreparedBody::File(file.clone());
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let seen = server.join().expect("server");
    let _ = std::fs::remove_file(&path);
    assert_eq!(res.error, None);
    assert!(seen[0].starts_with("PUT /up"));
    assert!(seen[0].contains("Content-Length: 7") || seen[0].contains("content-length: 7"));
    assert!(seen[0].ends_with("\x00\x01bytes"));
    assert!(timeline_has(&res, &format!("<file {file}>")));

    let mut gone = prepared(format!("{base}/up"));
    gone.body = PreparedBody::File(file.clone());
    let res = send(
        gone,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &crate::platform::testing::Recorder::default(),
    );
    let err = res.error.expect("missing file");
    assert!(err.starts_with(&format!("Could not read file {file}")), "{err}");
}
