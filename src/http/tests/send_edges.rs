//! Edge cases of sending: CA and client certificate loading, proxies, an unusable user agent, OAuth browser failure and the Digest probe.

use super::*;
use crate::platform::testing::Recorder;
use std::path::PathBuf;

use super::send::{ok, prepared, serve, timeline_has};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-send-edges-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn an_unreadable_ca_file_is_reported_and_the_request_still_goes() {
    let (base, server) = serve(vec![ok("plain")]);
    let tls = Tls {
        ca: "/definitely/not/here/ca.pem".into(),
        client: None,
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
    let _ = std::fs::remove_dir_all(dir);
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
        ca: String::new(),
        client: Some((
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
        client: Some(("/nope/crt.pem".into(), "/nope/key.pem".into())),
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
    let _ = std::fs::remove_dir_all(dir);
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
