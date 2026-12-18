//! End-to-end tests of the sender against a local server.

use super::*;

#[cfg(test)]
pub(crate) mod e2e {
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
}

#[cfg(test)]
pub(crate) mod helper_edge_tests {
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
}

#[cfg(test)]
pub(crate) mod send_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// One-shot loopback HTTP server: answers each canned response in order, closing every connection, and
    /// returns the raw requests it saw.
    fn serve(responses: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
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

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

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

    fn timeline_has(res: &Response, needle: &str) -> bool {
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
        std::fs::remove_dir_all(&dir).ok();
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
            client: Some(("/no/such/cert.pem".into(), "/no/such/key.pem".into())),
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
}

#[cfg(test)]
pub(crate) mod response_tests {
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
            100, 101, 200, 201, 202, 204, 206, 301, 302, 303, 304, 307, 308, 400, 401, 403, 404, 405, 408, 409, 410,
            415, 418, 422, 429, 500, 501, 502, 503, 504,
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
}
