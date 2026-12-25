//! gRPC support: `.proto` files are compiled with `protox`, messages are (de)serialised to/from JSON with
//! `prost-reflect`, and calls go through tonic using a raw-bytes codec. Unary and server-streaming calls.

pub mod codec;
mod reflection;
mod stream;
use codec::*;

pub use reflection::reflect;
pub use stream::GrpcStream;

use bytes::{Buf, BufMut};
use prost::Message;
use prost_reflect::{DescriptorPool, DynamicMessage};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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

/// The paths in a list typed as one line: separated by `;`, commas or new lines, blanks dropped.
pub fn split_paths(list: &str) -> Vec<String> {
    list.split([';', '\n', ','])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Compile one or more `.proto` files, listed as [`split_paths`] reads them.
pub fn load_proto(path: &str) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    load_protos(&split_paths(path), &[])
}

/// Compile `.proto` files. Their imports are looked up in `includes`, then in the folder of each file.
pub fn load_protos(files: &[String], includes: &[String]) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    if files.is_empty() {
        return Err("no proto file given".into());
    }
    let mut dirs: Vec<std::path::PathBuf> = includes.iter().map(std::path::PathBuf::from).collect();
    for f in files {
        let parent = std::path::Path::new(f).parent().unwrap_or(std::path::Path::new("."));
        let parent = if parent.as_os_str().is_empty() {
            std::path::Path::new(".")
        } else {
            parent
        };
        if !dirs.iter().any(|d| d == parent) {
            dirs.push(parent.to_path_buf());
        }
    }
    let fds = protox::compile(files, &dirs).map_err(|e| format!("{e}"))?;
    let pool = DescriptorPool::from_file_descriptor_set(fds).map_err(|e| format!("{e}"))?;
    methods_of(pool, "no services found in the proto files")
}

/// Every method of every service in a pool.
fn methods_of(pool: DescriptorPool, none: &str) -> Result<(DescriptorPool, Vec<MethodInfo>), String> {
    let mut methods = vec![];
    for svc in pool.services() {
        if svc.full_name().starts_with("grpc.reflection.") {
            continue;
        }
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
        return Err(none.into());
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

/// What a call sends besides its message: metadata, and the TLS settings for `https://` and `grpcs://` addresses.
#[derive(Clone, Debug, Default)]
pub struct CallOptions {
    pub metadata: Vec<(String, String)>,
    pub tls: crate::tls::TlsSettings,
}

/// Blocking call with the default TLS settings (runs its own runtime on a dedicated thread).
pub fn call(
    pool: DescriptorPool,
    path: String,
    address: String,
    json: String,
    metadata: Vec<(String, String)>,
) -> Result<GrpcResult, String> {
    let opts = CallOptions {
        metadata,
        ..CallOptions::default()
    };
    call_with(pool, path, address, json, opts, Arc::new(AtomicBool::new(false)))
}

/// Blocking call with its own options. Setting `cancel` stops the call; it then ends with the `Cancelled` status.
pub fn call_with(
    pool: DescriptorPool,
    path: String,
    address: String,
    json: String,
    opts: CallOptions,
    cancel: Arc<AtomicBool>,
) -> Result<GrpcResult, String> {
    spawn_worker(16 * 1024 * 1024, move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        rt.block_on(async move {
            tokio::select! {
                r = call_async(pool, path, address, json, opts) => r,
                () = cancelled(&cancel) => Ok(GrpcResult {
                    status: "Cancelled".into(),
                    detail: "The call was cancelled".into(),
                    ..GrpcResult::default()
                }),
            }
        })
    })
}

/// Resolves once `flag` is set.
async fn cancelled(flag: &AtomicBool) {
    while !flag.load(Ordering::SeqCst) {
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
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
    opts: CallOptions,
) -> Result<GrpcResult, String> {
    let m = find_method(&pool, &path).ok_or_else(|| format!("method {path} not found in the proto"))?;
    if m.is_client_streaming() {
        return Err("client-streaming calls are not supported (unary and server-streaming only)".into());
    }
    let req_msg = message_from_json(m.input(), &json)?;
    let mut request = tonic::Request::new(req_msg.encode_to_vec());
    apply_metadata(&mut request, &opts.metadata)?;

    let mut res = GrpcResult::default();
    let channel = connect(&address, &opts.tls, &mut res.log).await?;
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

/// Open a channel to an address. `https://` and `grpcs://` use TLS with `tls`; an address without a scheme, or with
/// `http://` or `grpc://`, is plain HTTP/2. Notes on what was used go to `log`.
async fn connect(
    address: &str,
    tls: &crate::tls::TlsSettings,
    log: &mut Vec<String>,
) -> Result<tonic::transport::Channel, String> {
    let addr = address.trim();
    let secure = addr.starts_with("https://") || addr.starts_with("grpcs://");
    let uri = if addr.contains("://") {
        addr.replace("grpcs://", "https://").replace("grpc://", "http://")
    } else {
        format!("http://{addr}")
    };
    let parsed: http::Uri = uri.parse().map_err(|e| format!("bad address: {e}"))?;
    let host = parsed
        .host()
        .ok_or("bad address: no host")?
        .trim_matches(['[', ']'])
        .to_string();
    let port = parsed.port_u16().unwrap_or(if secure { 443 } else { 80 });
    log.push(format!("Connecting to {uri}"));
    // The connection itself is made below, so the endpoint carries the plain form of the address.
    let ep = tonic::transport::Endpoint::from_shared(format!(
        "http://{}",
        parsed.authority().map(|a| a.as_str()).unwrap_or("")
    ))
    .map_err(|e| format!("bad address: {e}"))?
    .connect_timeout(std::time::Duration::from_secs(10))
    .timeout(std::time::Duration::from_secs(60));
    if !secure {
        return ep
            .connect()
            .await
            .map_err(|e| format!("connection failed: {}", explain(&e)));
    }
    if !tls.verify {
        log.push("Certificate checking is off for this call: any server certificate is accepted".into());
    }
    if !tls.ca.trim().is_empty() {
        log.push(format!("Using CA certificate {}", tls.ca.trim()));
    }
    if let Some(c) = &tls.client {
        log.push(format!("Using client certificate {}", c.cert.trim()));
    }
    let config = crate::tls::client_config(tls, &[b"h2"])?;
    let connector = tower::service_fn(move |_: http::Uri| {
        let (config, host) = (config.clone(), host.clone());
        async move {
            let tcp = tokio::net::TcpStream::connect((host.as_str(), port)).await?;
            let name = rustls::pki_types::ServerName::try_from(host)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
            let stream = tokio_rustls::TlsConnector::from(config).connect(name, tcp).await?;
            Ok::<_, std::io::Error>(hyper_util::rt::TokioIo::new(stream))
        }
    });
    ep.connect_with_connector(connector)
        .await
        .map_err(|e| format!("connection failed: {}", explain(&e)))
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
