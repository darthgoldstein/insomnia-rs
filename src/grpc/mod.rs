//! gRPC support: `.proto` files are compiled with `protox`, messages are (de)serialised to/from JSON with
//! `prost-reflect`, and calls go through tonic using a raw-bytes codec. Unary and server-streaming calls.

mod codec;
mod stream;
use codec::*;

pub use stream::GrpcStream;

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
    spawn_worker(16 * 1024 * 1024, move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        rt.block_on(call_async(pool, path, address, json, metadata))
    })
}

/// Run `job` on its own thread with the given stack size and wait for its result.
fn spawn_worker<F>(stack: usize, job: F) -> Result<GrpcResult, String>
where
    F: FnOnce() -> Result<GrpcResult, String> + Send + 'static,
{
    std::thread::Builder::new()
        .stack_size(stack)
        .spawn(job)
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
    let req_msg = message_from_json(m.input(), &json)?;
    let mut request = tonic::Request::new(req_msg.encode_to_vec());
    apply_metadata(&mut request, &metadata)?;

    let (uri, ep) = endpoint(&address)?;
    let ep = ep.timeout(std::time::Duration::from_secs(60));
    let mut res = GrpcResult::default();
    res.log.push(format!("Connecting to {uri}"));
    let channel = ep
        .connect()
        .await
        .map_err(|e| format!("connection failed: {}", explain(&e)))?;
    let mut client = tonic::client::Grpc::new(channel);
    client.ready().await.map_err(|e| format!("connection not ready: {e}"))?;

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

/// Parse a JSON message against a message type. An empty body is an empty message.
fn message_from_json(desc: prost_reflect::MessageDescriptor, json: &str) -> Result<DynamicMessage, String> {
    let mut de = serde_json::Deserializer::from_str(if json.trim().is_empty() { "{}" } else { json });
    let msg = DynamicMessage::deserialize(desc.clone(), &mut de)
        .map_err(|e| format!("request JSON does not match {}: {e}", desc.name()))?;
    de.end().map_err(|e| format!("request JSON: {e}"))?;
    Ok(msg)
}

/// Add the request's metadata (name/value pairs) to an outgoing request.
fn apply_metadata<T>(request: &mut tonic::Request<T>, metadata: &[(String, String)]) -> Result<(), String> {
    for (k, v) in metadata {
        let key = tonic::metadata::MetadataKey::from_bytes(k.to_lowercase().as_bytes())
            .map_err(|e| format!("bad metadata key {k}: {e}"))?;
        let val = tonic::metadata::MetadataValue::try_from(v.as_str())
            .map_err(|e| format!("bad metadata value for {k}: {e}"))?;
        request.metadata_mut().insert(key, val);
    }
    Ok(())
}

/// The URI and channel endpoint for an address. `https://` and `grpcs://` use TLS with the webpki roots;
/// an address without a scheme is plain HTTP.
fn endpoint(address: &str) -> Result<(String, tonic::transport::Endpoint), String> {
    let addr = address.trim();
    let tls = addr.starts_with("https://") || addr.starts_with("grpcs://");
    let uri = if addr.contains("://") {
        addr.replace("grpcs://", "https://").replace("grpc://", "http://")
    } else {
        format!("http://{addr}")
    };
    let mut ep = tonic::transport::Endpoint::from_shared(uri.clone())
        .map_err(|e| format!("bad address: {e}"))?
        .connect_timeout(std::time::Duration::from_secs(10));
    if tls {
        ep = ep
            .tls_config(tonic::transport::ClientTlsConfig::new().with_webpki_roots())
            .map_err(|e| e.to_string())?;
    }
    Ok((uri, ep))
}

/// An error with its whole chain of sources, joined with ": ".
fn explain(e: &(dyn std::error::Error + 'static)) -> String {
    let mut msg = e.to_string();
    let mut src = e.source();
    while let Some(s) = src {
        msg += &format!(": {s}");
        src = s.source();
    }
    msg
}

#[cfg(test)]
pub(crate) mod tests;
