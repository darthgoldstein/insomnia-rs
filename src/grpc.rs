//! gRPC support: `.proto` files are compiled with `protox`, messages are (de)serialised to/from JSON with
//! `prost-reflect`, and calls go through tonic using a raw-bytes codec. Unary and server-streaming calls.
use bytes::{Buf, BufMut};
use prost::Message;
use prost_reflect::{DescriptorPool, DynamicMessage};
use std::time::Instant;
use tonic::Status;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};

#[derive(Clone, Debug)]
pub struct MethodInfo {
    /// "/pkg.Service/Method"
    pub path: String,
    pub label: String,
    pub client_streaming: bool,
    pub server_streaming: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GrpcResult {
    pub messages: Vec<String>,
    pub status: String,
    pub detail: String,
    pub elapsed_ms: u128,
    pub log: Vec<String>,
}

pub fn load_proto(path: &str) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    let p = std::path::Path::new(path);
    let dir = p.parent().unwrap_or(std::path::Path::new("."));
    let file = p.file_name().and_then(|f| f.to_str()).ok_or("invalid proto path")?;
    let fds = protox::compile([file], [dir]).map_err(|e| format!("{e}"))?;
    let pool = DescriptorPool::from_file_descriptor_set(fds).map_err(|e| format!("{e}"))?;
    let mut methods = vec![];
    for svc in pool.services() {
        for m in svc.methods() {
            methods.push(MethodInfo {
                path: format!("/{}/{}", svc.full_name(), m.name()),
                label: format!("{}/{}", svc.name(), m.name()),
                client_streaming: m.is_client_streaming(),
                server_streaming: m.is_server_streaming(),
            });
        }
    }
    if methods.is_empty() {
        return Err("no services found in the proto file".into());
    }
    Ok((pool, methods))
}

/// A JSON skeleton for the request message of a method (default values for every field).
pub fn request_template(pool: &DescriptorPool, path: &str) -> String {
    let Some(m) = find_method(pool, path) else {
        return "{}".into();
    };
    let msg = DynamicMessage::new(m.input());
    let opts = prost_reflect::SerializeOptions::new().skip_default_fields(false);
    let mut out = vec![];
    let mut ser = serde_json::Serializer::pretty(&mut out);
    if msg.serialize_with_options(&mut ser, &opts).is_err() {
        return "{}".into();
    }
    String::from_utf8(out).unwrap_or_else(|_| "{}".into())
}

fn find_method(pool: &DescriptorPool, path: &str) -> Option<prost_reflect::MethodDescriptor> {
    let (svc, name) = path.trim_start_matches('/').split_once('/')?;
    pool.get_service_by_name(svc)?.methods().find(|m| m.name() == name)
}

struct RawCodec;
struct RawEnc;
struct RawDec;

impl Encoder for RawEnc {
    type Item = Vec<u8>;
    type Error = Status;
    fn encode(&mut self, item: Vec<u8>, dst: &mut EncodeBuf<'_>) -> Result<(), Status> {
        dst.put_slice(&item);
        Ok(())
    }
}
impl Decoder for RawDec {
    type Item = Vec<u8>;
    type Error = Status;
    fn decode(&mut self, src: &mut DecodeBuf<'_>) -> Result<Option<Vec<u8>>, Status> {
        let mut v = vec![0u8; src.remaining()];
        src.copy_to_slice(&mut v);
        Ok(Some(v))
    }
}
impl Codec for RawCodec {
    type Encode = Vec<u8>;
    type Decode = Vec<u8>;
    type Encoder = RawEnc;
    type Decoder = RawDec;
    fn encoder(&mut self) -> RawEnc {
        RawEnc
    }
    fn decoder(&mut self) -> RawDec {
        RawDec
    }
}

fn to_json(msg: &DynamicMessage) -> String {
    let opts = prost_reflect::SerializeOptions::new().skip_default_fields(false);
    let mut out = vec![];
    let mut ser = serde_json::Serializer::pretty(&mut out);
    match msg.serialize_with_options(&mut ser, &opts) {
        Ok(_) => String::from_utf8(out).unwrap_or_default(),
        Err(e) => format!("<could not render message: {e}>"),
    }
}

/// Blocking call (runs its own runtime on a dedicated thread).
pub fn call(
    pool: DescriptorPool,
    path: String,
    address: String,
    json: String,
    metadata: Vec<(String, String)>,
) -> Result<GrpcResult, String> {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            rt.block_on(call_async(pool, path, address, json, metadata))
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "gRPC worker crashed".to_string())?
}

async fn call_async(
    pool: DescriptorPool,
    path: String,
    address: String,
    json: String,
    metadata: Vec<(String, String)>,
) -> Result<GrpcResult, String> {
    let m = find_method(&pool, &path).ok_or_else(|| format!("method {path} not found in the proto"))?;
    if m.is_client_streaming() {
        return Err("client-streaming calls are not supported (unary and server-streaming only)".into());
    }
    let req_msg = {
        let mut de = serde_json::Deserializer::from_str(if json.trim().is_empty() { "{}" } else { &json });
        let msg = DynamicMessage::deserialize(m.input(), &mut de)
            .map_err(|e| format!("request JSON does not match {}: {e}", m.input().name()))?;
        de.end().map_err(|e| format!("request JSON: {e}"))?;
        msg
    };
    let bytes = req_msg.encode_to_vec();

    let addr = address.trim();
    let tls = addr.starts_with("https://") || addr.starts_with("grpcs://");
    let uri = if addr.contains("://") {
        addr.replace("grpcs://", "https://").replace("grpc://", "http://")
    } else {
        format!("http://{addr}")
    };
    let mut ep = tonic::transport::Endpoint::from_shared(uri.clone())
        .map_err(|e| format!("bad address: {e}"))?
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(60));
    if tls {
        ep = ep
            .tls_config(tonic::transport::ClientTlsConfig::new().with_webpki_roots())
            .map_err(|e| e.to_string())?;
    }
    let mut res = GrpcResult::default();
    res.log.push(format!("Connecting to {uri}"));
    let channel = ep.connect().await.map_err(|e| {
        let mut msg = format!("connection failed: {e}");
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            msg += &format!(": {s}");
            src = s.source();
        }
        msg
    })?;
    let mut client = tonic::client::Grpc::new(channel);
    client.ready().await.map_err(|e| format!("connection not ready: {e}"))?;

    let mut request = tonic::Request::new(bytes);
    for (k, v) in &metadata {
        let key = tonic::metadata::MetadataKey::from_bytes(k.to_lowercase().as_bytes())
            .map_err(|e| format!("bad metadata key {k}: {e}"))?;
        let val = tonic::metadata::MetadataValue::try_from(v.as_str())
            .map_err(|e| format!("bad metadata value for {k}: {e}"))?;
        request.metadata_mut().insert(key, val);
    }
    let pq: http::uri::PathAndQuery = path.parse().map_err(|e| format!("bad method path: {e}"))?;
    res.log.push(format!("→ {path}"));
    let start = Instant::now();
    let out_desc = m.output();
    if m.is_server_streaming() {
        match client.server_streaming(request, pq, RawCodec).await {
            Ok(resp) => {
                let mut stream = resp.into_inner();
                loop {
                    match stream.message().await {
                        Ok(Some(b)) => match DynamicMessage::decode(out_desc.clone(), &b[..]) {
                            Ok(msg) => res.messages.push(to_json(&msg)),
                            Err(e) => res.messages.push(format!("<undecodable message: {e}>")),
                        },
                        Ok(None) => break,
                        Err(s) => {
                            res.status = format!("{:?}", s.code());
                            res.detail = s.message().to_string();
                            res.elapsed_ms = start.elapsed().as_millis();
                            return Ok(res);
                        }
                    }
                }
                res.status = "Ok".into();
            }
            Err(s) => {
                res.status = format!("{:?}", s.code());
                res.detail = s.message().to_string();
            }
        }
    } else {
        match client.unary(request, pq, RawCodec).await {
            Ok(resp) => {
                let b = resp.into_inner();
                match DynamicMessage::decode(out_desc, &b[..]) {
                    Ok(msg) => res.messages.push(to_json(&msg)),
                    Err(e) => res.messages.push(format!("<undecodable message: {e}>")),
                }
                res.status = "Ok".into();
            }
            Err(s) => {
                res.status = format!("{:?}", s.code());
                res.detail = s.message().to_string();
            }
        }
    }
    res.elapsed_ms = start.elapsed().as_millis();
    Ok(res)
}

#[cfg(test)]
mod tests {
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
}
