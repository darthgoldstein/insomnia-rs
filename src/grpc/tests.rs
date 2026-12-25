use super::*;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tonic::codegen::Service;

pub(crate) const PROTO: &str = "syntax = \"proto3\";\npackage t;\nmessage M { string a = 1; int32 n = 2; repeated string tags = 3; }\nservice Echo { rpc Say(M) returns (M); rpc Many(M) returns (stream M); rpc Fail(M) returns (M); rpc Cut(M) returns (stream M); rpc Junk(M) returns (M); rpc JunkStream(M) returns (stream M); rpc BoomStream(M) returns (stream M); rpc FailStream(M) returns (stream M); rpc Chat(stream M) returns (stream M); }\n";

/// A `Wk` whose `payload` names a message type that no pool knows about.
fn alien_reply() -> Vec<u8> {
    let url = b"type.googleapis.com/nope.Gone";
    let mut any = vec![0x0a, url.len() as u8];
    any.extend_from_slice(url);
    let mut wk = vec![0x1a, any.len() as u8];
    wk.extend(any);
    wk
}

#[derive(Clone)]
struct EchoSvc;
impl tonic::server::NamedService for EchoSvc {
    const NAME: &'static str = "t.Echo";
}
impl Service<http::Request<tonic::body::Body>> for EchoSvc {
    type Response = http::Response<tonic::body::Body>;
    type Error = std::convert::Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;
    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }
    fn call(&mut self, req: http::Request<tonic::body::Body>) -> Self::Future {
        let path = req.uri().path().to_string();
        let cut = path.ends_with("Cut");
        let junk = path.ends_with("Junk");
        let many = cut
            || path.ends_with("Many")
            || path.ends_with("JunkStream")
            || path.ends_with("BoomStream")
            || path.ends_with("FailStream");
        let fail = path.ends_with("Fail");
        let alien = path.ends_with("Alien");
        Box::pin(async move {
            if path.ends_with("Hang") {
                // Never answers in a test's time, so a client can cancel it.
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            }
            let mut grpc = tonic::server::Grpc::new(RawCodec);
            if path.ends_with("Chat") {
                // Bidirectional echo: every message is sent straight back as it arrives.
                struct Chat;
                impl tonic::server::StreamingService<Vec<u8>> for Chat {
                    type Response = Vec<u8>;
                    type ResponseStream = tokio_stream::wrappers::ReceiverStream<Result<Vec<u8>, Status>>;
                    type Future =
                        Pin<Box<dyn Future<Output = Result<tonic::Response<Self::ResponseStream>, Status>> + Send>>;
                    fn call(&mut self, req: tonic::Request<tonic::Streaming<Vec<u8>>>) -> Self::Future {
                        let mut inbound = req.into_inner();
                        Box::pin(async move {
                            let (tx, rx) = tokio::sync::mpsc::channel(16);
                            tokio::spawn(async move {
                                while let Ok(Some(m)) = inbound.message().await {
                                    if tx.send(Ok(m)).await.is_err() {
                                        break;
                                    }
                                }
                            });
                            Ok(tonic::Response::new(tokio_stream::wrappers::ReceiverStream::new(rx)))
                        })
                    }
                }
                return Ok(grpc.streaming(Chat, req).await);
            }
            if many {
                struct S {
                    cut: bool,
                    junk: bool,
                    boom: bool,
                    fail: bool,
                }
                impl tonic::server::ServerStreamingService<Vec<u8>> for S {
                    type Response = Vec<u8>;
                    type ResponseStream = futures_core_stream::Iter;
                    type Future = std::future::Ready<Result<tonic::Response<Self::ResponseStream>, Status>>;
                    fn call(&mut self, r: tonic::Request<Vec<u8>>) -> Self::Future {
                        if self.fail {
                            return std::future::ready(Err(Status::permission_denied("no stream")));
                        }
                        let b = r.into_inner();
                        let items: Vec<Result<Vec<u8>, Status>> = if self.junk {
                            // Bytes that are not a protobuf message.
                            vec![Ok(vec![0xff, 0xff, 0xff])]
                        } else if self.boom {
                            vec![Err(Status::permission_denied("stream refused"))]
                        } else if self.cut {
                            // Two messages, then the connection is torn down with an error status.
                            vec![Ok(b.clone()), Ok(b), Err(Status::aborted("cut off"))]
                        } else {
                            vec![Ok(b.clone()), Ok(b), Ok(vec![])]
                        };
                        std::future::ready(Ok(tonic::Response::new(futures_core_stream::Iter(items.into_iter()))))
                    }
                }
                let boom = path.ends_with("BoomStream");
                let junk = path.ends_with("JunkStream");
                let fail = path.ends_with("FailStream");
                Ok(grpc.server_streaming(S { cut, junk, boom, fail }, req).await)
            } else {
                struct S {
                    fail: bool,
                    junk: bool,
                    alien: bool,
                }
                impl tonic::server::UnaryService<Vec<u8>> for S {
                    type Response = Vec<u8>;
                    type Future = std::future::Ready<Result<tonic::Response<Vec<u8>>, Status>>;
                    fn call(&mut self, r: tonic::Request<Vec<u8>>) -> Self::Future {
                        if self.fail {
                            return std::future::ready(Err(Status::permission_denied("no entry")));
                        }
                        if self.junk {
                            return std::future::ready(Ok(tonic::Response::new(vec![0xff, 0xff, 0xff])));
                        }
                        if self.alien {
                            return std::future::ready(Ok(tonic::Response::new(alien_reply())));
                        }
                        if r.metadata().get("x-token").is_none() {
                            return std::future::ready(Err(Status::unauthenticated("token required")));
                        }
                        std::future::ready(Ok(tonic::Response::new(r.into_inner())))
                    }
                }
                Ok(grpc.unary(S { fail, junk, alien }, req).await)
            }
        })
    }
}

/// Tiny `Stream` over a vector of already-encoded messages.
mod futures_core_stream {
    use std::pin::Pin;
    use std::task::{Context, Poll};
    pub struct Iter(pub std::vec::IntoIter<Result<Vec<u8>, tonic::Status>>);
    impl tokio_stream::Stream for Iter {
        type Item = Result<Vec<u8>, tonic::Status>;
        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            Poll::Ready(self.0.next())
        }
    }
}

#[test]
fn unary_and_streaming_roundtrip_against_local_server() {
    let dir = std::env::temp_dir().join(format!("rustomnia-grpc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.proto");
    std::fs::write(&file, PROTO).unwrap();
    let (pool, methods) = load_proto(file.to_str().unwrap()).unwrap();
    assert_eq!(methods.len(), 9);
    assert!(methods.iter().any(|m| m.path == "/t.Echo/Say" && !m.server_streaming));
    assert!(methods.iter().any(|m| m.path == "/t.Echo/Many" && m.server_streaming));
    assert!(request_template(&pool, "/t.Echo/Say").contains("\"tags\""));

    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            let inc = tonic::transport::server::TcpIncoming::from(l);
            let _ = tonic::transport::Server::builder()
                .add_service(EchoSvc)
                .serve_with_incoming(inc)
                .await;
        });
    });
    std::thread::sleep(std::time::Duration::from_millis(300));

    let r = call(
        pool.clone(),
        "/t.Echo/Say".into(),
        format!("127.0.0.1:{port}"),
        "{\"a\":\"hi\",\"n\":7,\"tags\":[\"x\"]}".into(),
        vec![("x-token".into(), "abc".into())],
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    assert!(
        r.messages[0].contains("\"a\": \"hi\"") && r.messages[0].contains("\"n\": 7"),
        "{:?}",
        r.messages
    );

    let r = call(
        pool.clone(),
        "/t.Echo/Many".into(),
        format!("http://127.0.0.1:{port}"),
        "{\"a\":\"s\"}".into(),
        vec![],
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    assert_eq!(r.messages.len(), 3);

    assert!(
        call(
            pool.clone(),
            "/t.Echo/Say".into(),
            format!("127.0.0.1:{port}"),
            "{\"nope\":1}".into(),
            vec![]
        )
        .unwrap_err()
        .contains("does not match")
    );
    assert!(call(pool, "/t.Echo/Say".into(), "127.0.0.1:1".into(), "{}".into(), vec![]).is_err());
}

pub(crate) fn proto_file(name: &str, text: &str) -> std::path::PathBuf {
    // A folder per call: tests that share a name run at once, and one must never read another's half-written file.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rustomnia-grpc-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.proto");
    std::fs::write(&file, text).unwrap();
    file
}

#[test]
fn a_proto_without_services_is_rejected() {
    let file = proto_file(
        "empty",
        "syntax = \"proto3\";\npackage t;\nmessage M { string a = 1; }\n",
    );
    let err = load_proto(file.to_str().unwrap()).err().unwrap_or_default();
    assert!(err.contains("no services"), "{err}");
}

#[test]
fn a_missing_proto_file_is_reported() {
    assert!(load_proto("/definitely/not/here/t.proto").is_err());
    assert!(load_proto("").is_err());
}

#[test]
fn unknown_methods_have_an_empty_template() {
    let file = proto_file("template", PROTO);
    let (pool, _) = load_proto(file.to_str().unwrap()).unwrap();
    assert_eq!(request_template(&pool, "/t.Echo/Missing"), "{}");
    assert_eq!(request_template(&pool, "no-slash"), "{}");
}

#[test]
fn calls_fail_before_connecting_when_the_request_is_wrong() {
    let file = proto_file(
        "wrong",
        &format!("{PROTO}service Up {{ rpc Pack(stream M) returns (M); }}\n"),
    );
    let (pool, _) = load_proto(file.to_str().unwrap()).unwrap();
    let go = |path: &str, json: &str| call(pool.clone(), path.into(), "127.0.0.1:1".into(), json.into(), vec![]);
    let err = go("/t.Missing/Say", "{}").err().unwrap_or_default();
    assert!(err.contains("not found"), "{err}");
    let err = go("/t.Up/Pack", "{}").err().unwrap_or_default();
    assert!(err.contains("client-streaming"), "{err}");
    let err = go("/t.Echo/Say", "{\"n\":\"text\"}").err().unwrap_or_default();
    assert!(err.contains("does not match"), "{err}");
    let err = go("/t.Echo/Say", "{} trailing").err().unwrap_or_default();
    assert!(err.contains("request JSON"), "{err}");
}

#[test]
fn bad_metadata_and_addresses_are_rejected_before_connecting() {
    let file = proto_file("meta", PROTO);
    let (pool, _) = load_proto(file.to_str().unwrap()).unwrap();
    let run = |address: &str, metadata: Vec<(String, String)>| {
        call(
            pool.clone(),
            "/t.Echo/Say".into(),
            address.into(),
            "{}".into(),
            metadata,
        )
        .err()
        .unwrap_or_default()
    };
    let err = run("127.0.0.1:1", vec![("bad key".into(), "v".into())]);
    assert!(err.contains("bad metadata key"), "{err}");
    let err = run("127.0.0.1:1", vec![("x-ok".into(), "line\nbreak".into())]);
    assert!(err.contains("bad metadata value"), "{err}");
    let err = run("ht tp://bad address", vec![]);
    assert!(err.contains("bad address"), "{err}");
}

#[test]
fn unreachable_servers_are_reported_over_plain_and_tls() {
    let file = proto_file("unreachable", PROTO);
    let (pool, _) = load_proto(file.to_str().unwrap()).unwrap();
    for address in [
        "127.0.0.1:1",
        "grpc://127.0.0.1:1",
        "grpcs://127.0.0.1:1",
        "https://127.0.0.1:1",
    ] {
        let err = call(pool.clone(), "/t.Echo/Say".into(), address.into(), "{}".into(), vec![])
            .err()
            .unwrap_or_default();
        assert!(err.contains("connection"), "{address}: {err}");
    }
}

/// Start the echo server on an ephemeral port and return the port.
pub(crate) fn start_echo_server() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            let inc = tonic::transport::server::TcpIncoming::from(l);
            let _ = tonic::transport::Server::builder()
                .add_service(EchoSvc)
                .serve_with_incoming(inc)
                .await;
        });
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    port
}

/// The echo service over TLS with `cert` and `key`, asking for a client certificate signed by `client_ca` when one is
/// given. Returns the port.
pub(crate) fn start_tls_echo_server(cert: &str, key: &str, client_ca: Option<&str>) -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    let mut tls = tonic::transport::ServerTlsConfig::new().identity(tonic::transport::Identity::from_pem(cert, key));
    if let Some(ca) = client_ca {
        tls = tls.client_ca_root(tonic::transport::Certificate::from_pem(ca));
    }
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            let inc = tonic::transport::server::TcpIncoming::from(l);
            let _ = tonic::transport::Server::builder()
                .tls_config(tls)
                .unwrap()
                .add_service(EchoSvc)
                .serve_with_incoming(inc)
                .await;
        });
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    port
}

pub(crate) fn pool_for(name: &str, text: &str) -> DescriptorPool {
    let file = proto_file(name, text);
    load_proto(file.to_str().unwrap()).unwrap().0
}

#[test]
fn undecodable_replies_are_reported_inline_and_stream_errors_end_the_call() {
    let port = start_echo_server();
    let addr = format!("127.0.0.1:{port}");
    let meta = || vec![("x-token".into(), "t".into())];

    let r = call(
        pool_for("junk", PROTO),
        "/t.Echo/Junk".into(),
        addr.clone(),
        "{}".into(),
        meta(),
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    assert!(r.messages[0].contains("undecodable message"), "{r:?}");

    let r = call(
        pool_for("junks", PROTO),
        "/t.Echo/JunkStream".into(),
        addr.clone(),
        "{}".into(),
        meta(),
    )
    .unwrap();
    assert!(r.messages[0].contains("undecodable message"), "{r:?}");
    assert_eq!(r.status, "Ok", "{r:?}");

    let r = call(
        pool_for("boom", PROTO),
        "/t.Echo/BoomStream".into(),
        addr,
        "{}".into(),
        meta(),
    )
    .unwrap();
    assert!(r.messages.is_empty(), "{r:?}");
    assert_eq!(r.status, "PermissionDenied", "{r:?}");
    assert_eq!(r.detail, "stream refused");
}

#[test]
fn a_server_error_status_is_reported_with_its_message() {
    let port = start_echo_server();
    let pool = pool_for("status", PROTO);
    let r = call(
        pool,
        "/t.Echo/Fail".into(),
        format!("127.0.0.1:{port}"),
        "{}".into(),
        vec![("x-token".into(), "t".into())],
    )
    .unwrap();
    assert_ne!(r.status, "Ok", "{r:?}");
    assert!(
        r.status.to_lowercase().contains("permission"),
        "status was {}",
        r.status
    );
    assert!(r.detail.contains("no entry"), "detail was {}", r.detail);
    assert!(r.messages.is_empty());
}

#[test]
fn metadata_has_to_reach_the_server() {
    let port = start_echo_server();
    let pool = pool_for("metadata", PROTO);
    let without = call(
        pool.clone(),
        "/t.Echo/Say".into(),
        format!("127.0.0.1:{port}"),
        "{}".into(),
        vec![],
    )
    .unwrap();
    assert!(
        without.status.to_lowercase().contains("unauth"),
        "status was {}",
        without.status
    );
    assert!(without.detail.contains("token required"), "{}", without.detail);

    let with = call(
        pool,
        "/t.Echo/Say".into(),
        format!("127.0.0.1:{port}"),
        "{\"a\":\"m\"}".into(),
        vec![("X-Token".into(), "secret".into())],
    )
    .unwrap();
    assert_eq!(with.status, "Ok", "{with:?}");
    assert!(with.messages[0].contains("\"a\": \"m\""));
}

const RICH: &str = r#"syntax = "proto3";
package t;
enum Color { COLOR_UNSPECIFIED = 0; RED = 1; GREEN = 2; }
message Inner { string label = 1; }
message Rich {
  int64 big = 1;
  bytes raw = 2;
  Color color = 3;
  map<string, string> labels = 4;
  repeated Inner inners = 5;
  oneof pick {
    string text = 6;
    int32 number = 7;
  }
  bool flag = 8;
  double ratio = 9;
}
service Echo { rpc Say(Rich) returns (Rich); }
"#;

#[test]
fn rich_messages_round_trip_through_json_and_the_wire() {
    let port = start_echo_server();
    let pool = pool_for("rich", RICH);
    let json = r#"{
        "big": "9007199254740993",
        "raw": "AAEC",
        "color": "GREEN",
        "labels": {"env": "dev"},
        "inners": [{"label": "one"}, {"label": "two"}],
        "number": 42,
        "flag": true,
        "ratio": 0.5
    }"#;
    let r = call(
        pool,
        "/t.Echo/Say".into(),
        format!("127.0.0.1:{port}"),
        json.into(),
        vec![("x-token".into(), "t".into())],
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    let back: serde_json::Value = serde_json::from_str(&r.messages[0]).unwrap();
    assert_eq!(back["big"], "9007199254740993", "64-bit integers stay exact as strings");
    assert_eq!(back["raw"], "AAEC", "bytes travel as base64");
    assert_eq!(back["color"], "GREEN", "enums travel by name");
    assert_eq!(back["labels"]["env"], "dev");
    assert_eq!(back["inners"][1]["label"], "two");
    assert_eq!(back["number"], 42, "the oneof member that was set comes back");
    assert!(back.get("text").is_none(), "the other oneof member stays unset");
    assert_eq!(back["flag"], true);
    assert_eq!(back["ratio"], 0.5);
}

#[test]
fn an_unknown_enum_name_is_rejected_before_connecting() {
    let pool = pool_for("enum", RICH);
    let err = call(
        pool,
        "/t.Echo/Say".into(),
        "127.0.0.1:1".into(),
        "{\"color\": \"PURPLE\"}".into(),
        vec![],
    )
    .err()
    .unwrap_or_default();
    assert!(err.contains("does not match"), "{err}");
}

#[test]
fn an_invalid_proto_file_is_reported() {
    let file = proto_file("invalid", "syntax = \"proto3\";\nmessage { nope\n");
    assert!(load_proto(file.to_str().unwrap()).is_err());
}

#[test]
fn an_https_address_pointed_at_a_plain_server_fails_the_tls_handshake() {
    let port = start_echo_server();
    let pool = pool_for("tls-mismatch", PROTO);
    let err = call(
        pool,
        "/t.Echo/Say".into(),
        format!("https://127.0.0.1:{port}"),
        "{}".into(),
        vec![("x-token".into(), "t".into())],
    )
    .err()
    .unwrap_or_default();
    assert!(err.contains("connection"), "{err}");
}

#[test]
fn a_stream_cut_off_partway_keeps_the_messages_already_received() {
    let port = start_echo_server();
    let pool = pool_for("cut", PROTO);
    let r = call(
        pool,
        "/t.Echo/Cut".into(),
        format!("127.0.0.1:{port}"),
        "{\"a\":\"c\"}".into(),
        vec![("x-token".into(), "t".into())],
    )
    .unwrap();
    assert_eq!(r.messages.len(), 2, "{r:?}");
    assert!(
        r.messages.iter().all(|m| m.contains("\"a\": \"c\"")),
        "{:?}",
        r.messages
    );
    assert_eq!(r.status, "Aborted", "{r:?}");
    assert_eq!(r.detail, "cut off");
}

const WELL_KNOWN: &str = r#"syntax = "proto3";
package t;
import "google/protobuf/timestamp.proto";
import "google/protobuf/duration.proto";
import "google/protobuf/any.proto";
message Inner { string label = 1; }
message Wk {
  google.protobuf.Timestamp at = 1;
  google.protobuf.Duration took = 2;
  google.protobuf.Any payload = 3;
}
service Echo { rpc Say(Wk) returns (Wk); rpc Alien(Wk) returns (Wk); }
"#;

#[test]
fn well_known_types_use_their_json_forms() {
    let port = start_echo_server();
    let pool = pool_for("wkt", WELL_KNOWN);
    let json = r#"{
        "at": "2024-05-06T07:08:09.5Z",
        "took": "1.5s",
        "payload": {"@type": "type.googleapis.com/t.Inner", "label": "inside"}
    }"#;
    let r = call(
        pool.clone(),
        "/t.Echo/Say".into(),
        format!("127.0.0.1:{port}"),
        json.into(),
        vec![("x-token".into(), "t".into())],
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    let back: serde_json::Value = serde_json::from_str(&r.messages[0]).unwrap();
    assert_eq!(back["at"], "2024-05-06T07:08:09.500Z", "{back}");
    assert_eq!(back["took"], "1.500s", "{back}");
    assert_eq!(back["payload"]["@type"], "type.googleapis.com/t.Inner", "{back}");
    assert_eq!(back["payload"]["label"], "inside", "{back}");

    let err = call(
        pool,
        "/t.Echo/Say".into(),
        "127.0.0.1:1".into(),
        "{\"at\": \"yesterday\"}".into(),
        vec![],
    )
    .err()
    .unwrap_or_default();
    assert!(err.contains("does not match"), "{err}");
}

#[test]
fn a_stream_that_fails_to_start_reports_its_status() {
    let port = start_echo_server();
    let r = call(
        pool_for("fs", PROTO),
        "/t.Echo/FailStream".into(),
        format!("127.0.0.1:{port}"),
        "{}".into(),
        vec![],
    )
    .unwrap();
    assert_eq!(r.status, "PermissionDenied", "{r:?}");
    assert_eq!(r.detail, "no stream");
    assert!(r.messages.is_empty(), "{r:?}");
}

#[test]
fn an_unknown_any_type_in_a_reply_is_rendered_inline() {
    let port = start_echo_server();
    let r = call(
        pool_for("alien", WELL_KNOWN),
        "/t.Echo/Alien".into(),
        format!("127.0.0.1:{port}"),
        "{}".into(),
        vec![],
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    assert!(
        r.messages[0].starts_with("<could not render message:"),
        "{:?}",
        r.messages
    );
}

#[test]
fn a_worker_that_cannot_start_or_that_panics_is_reported() {
    let spawn = spawn_worker(usize::MAX, || Ok(GrpcResult::default()));
    assert!(spawn.is_err(), "{spawn:?}");
    let crashed = spawn_worker(1 << 20, || panic!("worker boom"));
    assert_eq!(crashed.unwrap_err(), "gRPC worker crashed");
}

pub(crate) const HANG_PROTO: &str = "syntax = \"proto3\";\npackage t;\nmessage M { string a = 1; }\nservice Echo { rpc Hang(M) returns (M); rpc Say(M) returns (M); }\n";

#[test]
fn a_cancelled_call_stops_at_once_with_the_cancelled_status() {
    let port = start_echo_server();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        flag.store(true, Ordering::SeqCst);
    });
    let start = Instant::now();
    let r = call_with(
        pool_for("hang", HANG_PROTO),
        "/t.Echo/Hang".into(),
        format!("127.0.0.1:{port}"),
        "{}".into(),
        CallOptions::default(),
        cancel,
    )
    .unwrap();
    assert_eq!(r.status, "Cancelled", "{r:?}");
    assert!(
        start.elapsed() < std::time::Duration::from_secs(5),
        "it did not wait for the server"
    );
}

fn tls_call(port: u16, tls: crate::tls::TlsSettings) -> Result<GrpcResult, String> {
    call_with(
        pool_for("tls", HANG_PROTO),
        "/t.Echo/Say".into(),
        format!("https://localhost:{port}"),
        r#"{"a":"secure"}"#.into(),
        CallOptions {
            metadata: vec![("x-token".into(), "t".into())],
            tls,
        },
        Arc::new(AtomicBool::new(false)),
    )
}

#[test]
fn a_tls_call_trusts_the_collection_ca_or_skips_checks_when_told() {
    use crate::tls::tests::{scratch_file, self_signed};
    let (cert, key) = self_signed();
    let port = start_tls_echo_server(&cert, &key, None);

    let err = tls_call(port, crate::tls::TlsSettings::default()).unwrap_err();
    assert!(
        err.contains("connection failed"),
        "an unknown certificate is refused: {err}"
    );

    let ca = scratch_file("grpc-ca.pem", &cert);
    let r = tls_call(
        port,
        crate::tls::TlsSettings {
            ca: ca.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    assert!(r.messages[0].contains("secure"));
    assert!(r.log.iter().any(|l| l.contains("Using CA certificate")), "{:?}", r.log);

    let r = tls_call(
        port,
        crate::tls::TlsSettings {
            verify: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(r.status, "Ok", "{r:?}");
    assert!(
        r.log.iter().any(|l| l.contains("any server certificate")),
        "{:?}",
        r.log
    );
}

#[test]
fn a_server_that_wants_a_client_certificate_gets_one() {
    use crate::tls::tests::{scratch_file, self_signed};
    let (server_cert, server_key) = self_signed();
    let (client_cert, client_key) = self_signed();
    let port = start_tls_echo_server(&server_cert, &server_key, Some(&client_cert));
    let ca = scratch_file("grpc-mtls-ca.pem", &server_cert);
    let without = tls_call(
        port,
        crate::tls::TlsSettings {
            ca: ca.clone(),
            ..Default::default()
        },
    );
    assert!(
        without.as_ref().map(|r| r.status != "Ok").unwrap_or(true),
        "no client certificate, no answer: {without:?}"
    );
    let with = tls_call(
        port,
        crate::tls::TlsSettings {
            ca,
            client: Some(crate::tls::ClientFiles::new(
                scratch_file("grpc-client.pem", &client_cert),
                scratch_file("grpc-client.key", &client_key),
            )),
            verify: true,
        },
    )
    .unwrap();
    assert_eq!(with.status, "Ok", "{with:?}");
    assert!(with.log.iter().any(|l| l.contains("Using client certificate")));
}

#[test]
fn a_pkcs12_client_certificate_unlocks_a_server_that_wants_one() {
    use crate::tls::tests::{pkcs12_file, scratch_file, self_signed};
    let (server_cert, server_key) = self_signed();
    let (bundle, client_cert) = pkcs12_file("grpc-bundle", "pw");
    let port = start_tls_echo_server(&server_cert, &server_key, Some(&client_cert));
    let with = tls_call(
        port,
        crate::tls::TlsSettings {
            ca: scratch_file("grpc-p12-ca.pem", &server_cert),
            client: Some(crate::tls::ClientFiles {
                passphrase: "pw".into(),
                ..crate::tls::ClientFiles::new(bundle, "")
            }),
            verify: true,
        },
    )
    .unwrap();
    assert_eq!(with.status, "Ok", "{with:?}");
}

#[test]
fn a_bad_tls_address_or_certificate_file_is_reported() {
    let err = tls_call(
        1,
        crate::tls::TlsSettings {
            ca: "/nonexistent/ca.pem".into(),
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(err.contains("/nonexistent/ca.pem"), "{err}");
    let err = call(
        pool_for("noaddr", HANG_PROTO),
        "/t.Echo/Say".into(),
        "https://".into(),
        "{}".into(),
        vec![],
    )
    .unwrap_err();
    assert!(err.contains("bad address"), "{err}");
}

#[test]
fn several_proto_files_load_together_with_imports_from_an_include_folder() {
    let root = std::env::temp_dir().join(format!("rustomnia-grpc-multi-{}", std::process::id()));
    let (shared, svc_a, svc_b) = (root.join("shared"), root.join("a"), root.join("b"));
    for d in [&shared, &svc_a, &svc_b] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(
        shared.join("common.proto"),
        "syntax = \"proto3\";\npackage common;\nmessage Id { string value = 1; }\n",
    )
    .unwrap();
    std::fs::write(
        svc_a.join("users.proto"),
        "syntax = \"proto3\";\npackage users;\nimport \"common.proto\";\nservice Users { rpc Get(common.Id) returns (common.Id); }\n",
    )
    .unwrap();
    std::fs::write(
        svc_b.join("orders.proto"),
        "syntax = \"proto3\";\npackage orders;\nimport \"common.proto\";\nservice Orders { rpc List(common.Id) returns (stream common.Id); }\n",
    )
    .unwrap();
    let files = [svc_a.join("users.proto"), svc_b.join("orders.proto")].map(|p| p.display().to_string());

    let err = load_protos(&files, &[]).unwrap_err();
    assert!(
        err.contains("common.proto"),
        "an import outside every folder is named: {err}"
    );

    let (pool, methods) = load_protos(&files, &[shared.display().to_string()]).expect("loads with the include folder");
    let labels: Vec<&str> = methods.iter().map(|m| m.label.as_str()).collect();
    assert_eq!(labels, ["Users/Get", "Orders/List"]);
    assert!(methods[1].server_streaming);
    assert!(request_template(&pool, "/users.Users/Get").contains("value"));

    let typed = format!("{}; {}\n", files[0], files[1]);
    assert_eq!(split_paths(&typed), files.to_vec());
    assert!(load_proto(" ; ").unwrap_err().contains("no proto file"));
}

/// The echo service plus a reflection service (`v1` or `v1alpha`) that describes `proto`. Returns the port.
pub(crate) fn start_reflecting_server(proto: &str, alpha: bool) -> u16 {
    let file = proto_file(if alpha { "reflect-alpha" } else { "reflect" }, proto);
    let fds = protox::compile([file.file_name().unwrap()], [file.parent().unwrap()]).unwrap();
    let bytes = fds.encode_to_vec();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let builder = tonic_reflection::server::Builder::configure().register_encoded_file_descriptor_set(&bytes);
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            let inc = tonic::transport::server::TcpIncoming::from(l);
            let server = tonic::transport::Server::builder().add_service(EchoSvc);
            let _ = if alpha {
                server
                    .add_service(builder.build_v1alpha().unwrap())
                    .serve_with_incoming(inc)
                    .await
            } else {
                server
                    .add_service(builder.build_v1().unwrap())
                    .serve_with_incoming(inc)
                    .await
            };
        });
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    port
}

#[test]
fn reflection_lists_the_servers_methods_and_their_messages() {
    for alpha in [false, true] {
        let port = start_reflecting_server(PROTO, alpha);
        let (pool, methods) = reflect(format!("127.0.0.1:{port}"), CallOptions::default()).expect("reflection works");
        assert!(methods.iter().any(|m| m.path == "/t.Echo/Say"), "{methods:?}");
        assert!(
            methods.iter().all(|m| !m.path.contains("reflection")),
            "the reflection service itself is left out"
        );
        assert!(request_template(&pool, "/t.Echo/Say").contains("tags"));
        // The reflected pool is good for a call.
        let r = call(
            pool,
            "/t.Echo/Say".into(),
            format!("127.0.0.1:{port}"),
            r#"{"a":"reflected"}"#.into(),
            vec![("x-token".into(), "t".into())],
        )
        .unwrap();
        assert_eq!(r.status, "Ok", "{r:?}");
    }
}

#[test]
fn a_server_without_reflection_says_so() {
    let port = start_echo_server();
    let err = reflect(format!("127.0.0.1:{port}"), CallOptions::default()).unwrap_err();
    assert!(
        err.contains("does not offer reflection") || err.contains("Unimplemented"),
        "{err}"
    );
    let err = reflect("127.0.0.1:1".into(), CallOptions::default()).unwrap_err();
    assert!(err.contains("connection failed"), "{err}");
}
