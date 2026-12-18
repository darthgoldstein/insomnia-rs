use super::*;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tonic::codegen::Service;

const PROTO: &str = "syntax = \"proto3\";\npackage t;\nmessage M { string a = 1; int32 n = 2; repeated string tags = 3; }\nservice Echo { rpc Say(M) returns (M); rpc Many(M) returns (stream M); }\n";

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
        let many = req.uri().path().ends_with("Many");
        Box::pin(async move {
            let mut grpc = tonic::server::Grpc::new(RawCodec);
            if many {
                struct S;
                impl tonic::server::ServerStreamingService<Vec<u8>> for S {
                    type Response = Vec<u8>;
                    type ResponseStream = futures_core_stream::Iter;
                    type Future = std::future::Ready<Result<tonic::Response<Self::ResponseStream>, Status>>;
                    fn call(&mut self, r: tonic::Request<Vec<u8>>) -> Self::Future {
                        let b = r.into_inner();
                        std::future::ready(Ok(tonic::Response::new(futures_core_stream::Iter(
                            vec![b.clone(), b, vec![]].into_iter(),
                        ))))
                    }
                }
                Ok(grpc.server_streaming(S, req).await)
            } else {
                struct S;
                impl tonic::server::UnaryService<Vec<u8>> for S {
                    type Response = Vec<u8>;
                    type Future = std::future::Ready<Result<tonic::Response<Vec<u8>>, Status>>;
                    fn call(&mut self, r: tonic::Request<Vec<u8>>) -> Self::Future {
                        std::future::ready(Ok(tonic::Response::new(r.into_inner())))
                    }
                }
                Ok(grpc.unary(S, req).await)
            }
        })
    }
}

/// Tiny `Stream` over a vector of already-encoded messages.
mod futures_core_stream {
    use std::pin::Pin;
    use std::task::{Context, Poll};
    pub struct Iter(pub std::vec::IntoIter<Vec<u8>>);
    impl tokio_stream::Stream for Iter {
        type Item = Result<Vec<u8>, tonic::Status>;
        fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
            Poll::Ready(self.0.next().map(Ok))
        }
    }
}

#[test]
fn unary_and_streaming_roundtrip_against_local_server() {
    let dir = std::env::temp_dir().join(format!("insomnia-grpc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.proto");
    std::fs::write(&file, PROTO).unwrap();
    let (pool, methods) = load_proto(file.to_str().unwrap()).unwrap();
    assert_eq!(methods.len(), 2);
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

fn proto_file(name: &str, text: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-grpc-{name}-{}", std::process::id()));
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
