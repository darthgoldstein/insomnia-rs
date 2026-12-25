//! Edge cases of sending: CA and client certificate loading, proxies, an unusable user agent, OAuth browser failure and the Digest probe.

use super::*;
use crate::platform::testing::Recorder;
use std::path::PathBuf;

use super::send::{ok, prepared, serve, timeline_has};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustomnia-send-edges-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn an_unreadable_ca_file_is_reported_and_the_request_still_goes() {
    let (base, server) = serve(vec![ok("plain")]);
    let tls = Tls {
        ca: "/definitely/not/here/ca.pem".into(),
        client: None,
        skip_verify: false,
    };
    let res = send(
        prepared(base),
        &Settings::default(),
        vec![],
        true,
        tls,
        &Recorder::default(),
    );
    assert!(
        timeline_has(&res, "Could not load CA certificate"),
        "{:?}",
        res.timeline
    );
    assert_eq!(res.status, 200);
    server.join().unwrap();
}

#[test]
fn a_valid_ca_certificate_is_trusted_and_named_in_the_timeline() {
    let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("cert");
    let dir = scratch("ca");
    let ca = dir.join("ca.pem");
    std::fs::write(&ca, key.cert.pem()).expect("write ca");
    let (base, server) = serve(vec![ok("trusted")]);
    let tls = Tls {
        ca: ca.to_string_lossy().into_owned(),
        client: None,
        skip_verify: false,
    };
    let res = send(
        prepared(base),
        &Settings::default(),
        vec![],
        true,
        tls,
        &Recorder::default(),
    );
    assert!(timeline_has(&res, "Using CA certificate"), "{:?}", res.timeline);
    server.join().unwrap();
    crate::test_util::remove_tree(dir);
}

#[test]
fn client_certificates_load_from_matching_files_and_fail_cleanly_otherwise() {
    let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("cert");
    let dir = scratch("client");
    let crt = dir.join("client.pem");
    let pem_key = dir.join("client.key");
    std::fs::write(&crt, key.cert.pem()).expect("write crt");
    std::fs::write(&pem_key, key.signing_key.serialize_pem()).expect("write key");

    let (base, server) = serve(vec![ok("id")]);
    let good = Tls {
        skip_verify: false,
        ca: String::new(),
        client: Some(crate::tls::ClientFiles::new(
            crt.to_string_lossy().into_owned(),
            pem_key.to_string_lossy().into_owned(),
        )),
    };
    let res = send(
        prepared(base),
        &Settings::default(),
        vec![],
        true,
        good,
        &Recorder::default(),
    );
    assert!(timeline_has(&res, "Using client certificate"), "{:?}", res.timeline);
    server.join().unwrap();

    let missing = Tls {
        ca: String::new(),
        client: Some(crate::tls::ClientFiles::new("/nope/crt.pem", "/nope/key.pem")),
        skip_verify: false,
    };
    let res = send(
        prepared("http://127.0.0.1:1/x".into()),
        &Settings::default(),
        vec![],
        true,
        missing,
        &Recorder::default(),
    );
    assert!(
        timeline_has(&res, "Could not load client certificate"),
        "{:?}",
        res.timeline
    );
    crate::test_util::remove_tree(dir);
}

#[test]
fn a_bad_proxy_is_ignored_and_a_good_one_is_used_with_its_exceptions() {
    let settings = Settings {
        proxy: "::not a proxy::".into(),
        ..Settings::default()
    };
    let res = send(
        prepared("http://127.0.0.1:1/x".into()),
        &settings,
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(timeline_has(&res, "Ignoring invalid proxy"), "{:?}", res.timeline);

    let settings = Settings {
        proxy: "http://127.0.0.1:1".into(),
        no_proxy: "localhost".into(),
        ..Settings::default()
    };
    let res = send(
        prepared("http://127.0.0.1:1/x".into()),
        &settings,
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(
        timeline_has(&res, "Using proxy http://127.0.0.1:1"),
        "{:?}",
        res.timeline
    );
}

#[test]
fn an_unusable_user_agent_stops_the_request_with_the_builder_error() {
    let settings = Settings {
        user_agent: "bad\nagent".into(),
        ..Settings::default()
    };
    let res = send(
        prepared("http://127.0.0.1:1/x".into()),
        &settings,
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(res.error.is_some(), "the client could not be built");
}

#[test]
fn an_authorization_code_flow_without_a_browser_reports_the_oauth_error() {
    let mut p = prepared("http://127.0.0.1:1/x".into());
    p.oauth = Some([
        "http://127.0.0.1:1/token".into(),
        "client".into(),
        "secret".into(),
        String::new(),
        "authorization_code".into(),
        String::new(),
        "http://127.0.0.1:8085/callback".into(),
    ]);
    let host = Recorder {
        fail_browse: true,
        ..Recorder::default()
    };
    let res = send(p, &Settings::default(), vec![], true, Tls::default(), &host);
    assert!(
        res.error.as_deref().is_some_and(|e| e.starts_with("OAuth 2:")),
        "{:?}",
        res.error
    );
}

#[test]
fn a_digest_probe_that_cannot_connect_is_recorded_and_the_request_fails() {
    let mut p = prepared("http://127.0.0.1:1/digest".into());
    p.digest = Some(("user".into(), "pw".into()));
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(timeline_has(&res, "Digest probe failed"), "{:?}", res.timeline);
    assert!(res.error.is_some());
}

/// A browser stand-in that answers the authorization redirect with `code=abc` and the state it was given.
#[derive(Debug)]
struct AnsweringBrowser {
    port: u16,
}

impl crate::platform::Host for AnsweringBrowser {
    fn run(&self, program: &str, args: &[&str], dir: &std::path::Path) -> std::io::Result<crate::platform::Output> {
        Recorder::default().run(program, args, dir)
    }
    fn open(&self, path: &std::path::Path) -> std::io::Result<()> {
        Recorder::default().open(path)
    }
    fn browse(&self, url: &str) -> std::io::Result<()> {
        use std::io::{Read, Write};
        let state = url.rsplit("state=").next().unwrap_or_default().to_string();
        let port = self.port;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            if let Ok(mut c) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                let _ = write!(c, "GET /cb?code=abc&state={state} HTTP/1.1\r\nHost: x\r\n\r\n");
                let mut out = String::new();
                let _ = c.read_to_string(&mut out);
            }
        });
        Ok(())
    }
}

#[test]
fn an_authorization_code_is_exchanged_for_a_bearer_token() {
    let free = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (base, server) = serve(vec![ok(r#"{"access_token":"tok123"}"#), ok("api")]);
    let mut p = prepared(format!("{base}/api"));
    p.oauth = Some([
        format!("{base}/token"),
        "client".into(),
        "secret".into(),
        "read".into(),
        "authorization_code".into(),
        "http://auth.example/authorize".into(),
        format!("http://127.0.0.1:{free}/cb"),
    ]);
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &AnsweringBrowser { port: free },
    );
    let seen = server.join().unwrap();
    assert!(
        seen[0].contains("code=abc") && seen[0].contains("redirect_uri="),
        "{seen:?}"
    );
    assert!(
        seen[1].to_lowercase().contains("authorization: bearer tok123"),
        "{seen:?}"
    );
    assert!(timeline_has(&res, "Received authorization code"), "{:?}", res.timeline);
    assert!(timeline_has(&res, "Requesting OAuth 2 token"), "{:?}", res.timeline);
}

#[test]
fn an_unreachable_token_endpoint_is_an_oauth_error() {
    let mut p = prepared("http://127.0.0.1:1/x".into());
    p.oauth = Some([
        "http://127.0.0.1:1/token".into(),
        "client".into(),
        "secret".into(),
        String::new(),
        "client_credentials".into(),
        String::new(),
        String::new(),
    ]);
    let res = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(
        res.error.as_deref().is_some_and(|e| e.starts_with("OAuth 2:")),
        "{:?}",
        res.error
    );
}

#[test]
fn a_digest_probe_sends_the_request_headers_too() {
    let (base, server) = serve(vec![ok("probe"), ok("body")]);
    let mut p = prepared(format!("{base}/d"));
    p.headers.push(("X-Trace".into(), "1".into()));
    p.digest = Some(("user".into(), "pw".into()));
    let _ = send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    let seen = server.join().unwrap();
    assert!(seen[0].to_lowercase().contains("x-trace: 1"), "{seen:?}");
}

#[test]
fn a_status_without_a_standard_reason_keeps_its_code() {
    let (base, server) = serve(vec![
        "HTTP/1.1 599 Custom\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
    ]);
    let res = send(
        prepared(format!("{base}/x")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    let _ = server.join();
    assert_eq!(res.status, 599, "{res:?}");
}

#[test]
fn a_body_cut_short_is_reported_as_a_read_error() {
    let (base, server) = serve(vec![
        "HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nab".into(),
    ]);
    let res = send(
        prepared(format!("{base}/x")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    let _ = server.join();
    assert!(
        res.error
            .as_deref()
            .is_some_and(|e| e.starts_with("Error reading body")),
        "{:?}",
        res.error
    );
}

#[test]
fn a_proxy_without_exceptions_is_used_for_every_host() {
    let settings = Settings {
        proxy: "http://127.0.0.1:1".into(),
        ..Settings::default()
    };
    let res = send(
        prepared("http://127.0.0.1:2/x".into()),
        &settings,
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(
        timeline_has(&res, "Using proxy http://127.0.0.1:1"),
        "{:?}",
        res.timeline
    );
}

/// A one-request HTTPS server on 127.0.0.1 with a self-signed certificate that is not in any trust store.
fn serve_https_once(body: &'static str) -> (String, std::thread::JoinHandle<()>) {
    serve_https_once_with(body, None)
}

/// [`serve_https_once`], requiring a client certificate signed by `client_ca` when one is given.
#[allow(deprecated)] // the ring provider; no post-quantum key exchange is needed for a local test server
fn serve_https_once_with(body: &'static str, client_ca: Option<&str>) -> (String, std::thread::JoinHandle<()>) {
    use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
    use std::io::{Read, Write};
    let key = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).expect("cert");
    let cert = CertificateDer::from(key.cert.der().to_vec());
    let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()));
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let builder = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .expect("protocol versions");
    let builder = match client_ca {
        Some(ca) => {
            use rustls::pki_types::pem::PemObject;
            let mut roots = rustls::RootCertStore::empty();
            roots
                .add(CertificateDer::from_pem_slice(ca.as_bytes()).expect("ca"))
                .expect("root");
            let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(roots.into(), provider)
                .build()
                .expect("verifier");
            builder.with_client_cert_verifier(verifier)
        }
        None => builder.with_no_client_auth(),
    };
    let config = builder.with_single_cert(vec![cert], private).expect("server config");
    let config = std::sync::Arc::new(config);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let Ok((sock, _)) = listener.accept() else { return };
        let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
        let Ok(conn) = rustls::ServerConnection::new(config) else {
            return;
        };
        let mut stream = rustls::StreamOwned::new(conn, sock);
        let mut buf = [0u8; 4096];
        let mut seen = Vec::new();
        while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => seen.extend_from_slice(&buf[..n]),
            }
        }
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.flush();
    });
    (format!("https://127.0.0.1:{port}/"), handle)
}

#[test]
fn a_server_that_wants_a_client_certificate_accepts_a_pkcs12_bundle_or_an_encrypted_key() {
    use crate::tls::tests::{encrypt_key, pkcs12_file, scratch_file};
    let (bundle, client_cert) = pkcs12_file("http-bundle", "pw");
    let leak = |s: String| -> &'static str { String::leak(s) };
    let ca = leak(client_cert);
    let send_with = |client: crate::tls::ClientFiles| {
        let (base, server) = serve_https_once_with("mutual", Some(ca));
        let tls = Tls {
            ca: String::new(),
            client: Some(client),
            skip_verify: true,
        };
        let res = send(
            prepared(base),
            &Settings::default(),
            vec![],
            true,
            tls,
            &Recorder::default(),
        );
        server.join().unwrap();
        res
    };
    let res = send_with(crate::tls::ClientFiles {
        passphrase: "pw".into(),
        ..crate::tls::ClientFiles::new(&bundle, "")
    });
    assert_eq!(res.text(), "mutual", "{:?}", res.timeline);

    // The wrong passphrase is reported, and the server then refuses the request.
    let res = send_with(crate::tls::ClientFiles {
        passphrase: "nope".into(),
        ..crate::tls::ClientFiles::new(&bundle, "")
    });
    assert!(timeline_has(&res, "wrong passphrase"), "{:?}", res.timeline);
    assert!(res.error.is_some());

    // The same certificate as PEM files with an encrypted key.
    let c = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let ca = leak(c.cert.pem());
    let (base, server) = serve_https_once_with("pem", Some(ca));
    let tls = Tls {
        ca: String::new(),
        client: Some(crate::tls::ClientFiles {
            passphrase: "pw".into(),
            ..crate::tls::ClientFiles::new(
                scratch_file("http-enc.pem", &c.cert.pem()),
                scratch_file("http-enc.key", &encrypt_key(&c.signing_key.serialize_pem(), "pw")),
            )
        }),
        skip_verify: true,
    };
    let res = send(
        prepared(base),
        &Settings::default(),
        vec![],
        true,
        tls,
        &Recorder::default(),
    );
    server.join().unwrap();
    assert_eq!(res.text(), "pem", "{:?}", res.timeline);
}

#[test]
fn an_untrusted_https_server_is_refused_unless_this_request_skips_verification() {
    let (base, server) = serve_https_once("secret");
    let res = send(
        prepared(base),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    assert!(res.error.is_some(), "verification is on by default: {:?}", res.timeline);
    server.join().unwrap();

    let (base, server) = serve_https_once("secret");
    let res = send(
        prepared(base),
        &Settings::default(),
        vec![],
        true,
        Tls {
            skip_verify: true,
            ..Tls::default()
        },
        &Recorder::default(),
    );
    assert!(res.error.is_none(), "{:?}", res.error);
    assert_eq!(res.status, 200);
    assert!(
        timeline_has(&res, "Server certificate is not verified for this request"),
        "{:?}",
        res.timeline
    );
    server.join().unwrap();
}

#[test]
fn a_proxy_address_with_credentials_authenticates_every_request() {
    let (base, server) = serve(vec![ok("through")]);
    let mut settings = Settings::default();
    settings.proxy = base.replacen("http://", "http://user:secret@", 1);
    let res = send(
        prepared("http://example.invalid/page".into()),
        &settings,
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    let seen = server.join().unwrap();
    assert_eq!(res.status, 200, "{:?}", res.error);
    assert!(
        seen.iter().any(|r| {
            r.lines().any(|l| {
                let l = l.trim_end();
                l.to_ascii_lowercase().starts_with("proxy-authorization:") && l.ends_with("Basic dXNlcjpzZWNyZXQ=")
            })
        }),
        "{seen:?}"
    );
}

#[test]
fn a_body_past_the_spill_limit_is_read_back_whole_from_its_file() {
    let body = "a".repeat(SPILL_BYTES + 4096);
    let (base, server) = serve(vec![ok(&body)]);
    let res = send(
        prepared(format!("{base}/big")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    server.join().expect("server");
    assert!(res.error.is_none(), "{:?}", res.error);
    let path = res.body_file.clone().expect("a large body is written to a file");
    assert!(res.body.is_empty(), "nothing is kept in memory once it spills");
    assert_eq!(res.size, body.len());
    assert_eq!(res.body_bytes().as_ref(), body.as_bytes());
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_small_body_stays_in_memory() {
    let (base, server) = serve(vec![ok("hello")]);
    let res = send(
        prepared(format!("{base}/small")),
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &Recorder::default(),
    );
    server.join().expect("server");
    assert!(res.body_file.is_none());
    assert_eq!(res.text(), "hello");
}
