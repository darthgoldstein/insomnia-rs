//! Live gRPC streams for client-streaming and bidirectional methods. A stream keeps its connection open on its
//! own thread: the UI queues messages into it and reads its log, the same way a WebSocket connection works.

use super::*;
use crate::ws::Dir;
use futures::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio_stream::wrappers::UnboundedReceiverStream;

type Log = Arc<Mutex<Vec<(Dir, String)>>>;

#[derive(Debug)]
pub struct GrpcStream {
    /// `Some(json)` queues a message; `None` ends the sending side.
    tx: UnboundedSender<Option<String>>,
    pub log: Log,
    /// Set while the server has accepted the call.
    pub open: Arc<AtomicBool>,
    /// Set once the worker thread has finished (the call ended, failed or was dropped).
    pub done: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    ended: bool,
}

impl Drop for GrpcStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn push(log: &Log, d: Dir, s: impl Into<String>) {
    crate::ws::push_capped(&mut log.lock().unwrap_or_else(PoisonError::into_inner), (d, s.into()));
}

/// Everything the worker thread shares with the UI.
struct Session {
    log: Log,
    open: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl GrpcStream {
    /// Start a call to `path` on its own thread. Messages queued before the server accepts the call are sent once it does.
    pub fn open(pool: DescriptorPool, path: String, address: String, metadata: Vec<(String, String)>) -> GrpcStream {
        let opts = CallOptions {
            metadata,
            ..CallOptions::default()
        };
        Self::open_with(pool, path, address, opts)
    }

    /// Start a call with its own options (metadata and TLS settings).
    pub fn open_with(pool: DescriptorPool, path: String, address: String, opts: CallOptions) -> GrpcStream {
        let (tx, rx) = unbounded_channel();
        let log: Log = Arc::new(Mutex::new(vec![(Dir::Info, format!("Connecting to {address}…"))]));
        let (open, done, stop) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let session = Session {
            log: log.clone(),
            open: open.clone(),
            stop: stop.clone(),
        };
        let done2 = done.clone();
        std::thread::spawn(move || {
            struct Done(Arc<AtomicBool>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::SeqCst);
                }
            }
            let _done = Done(done2);
            let outcome = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
                .and_then(|rt| rt.block_on(run(pool, path, address, opts, rx, &session)));
            if let Err(e) = outcome {
                push(&session.log, Dir::Err, e);
            }
            session.open.store(false, Ordering::SeqCst);
            push(&session.log, Dir::Info, "Stream closed");
        });
        GrpcStream {
            tx,
            log,
            open,
            done,
            stop,
            ended: false,
        }
    }

    /// Queue a JSON message. Messages sent after `end` are dropped.
    pub fn send(&self, json: String) {
        if !self.ended {
            let _ = self.tx.send(Some(json));
        }
    }

    /// End the sending side. The server then finishes its replies and the call completes.
    pub fn end(&mut self) {
        if !self.ended {
            self.ended = true;
            let _ = self.tx.send(None);
        }
    }

    /// Stop the call now, without waiting for the server's reply.
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// Whether the sending side is still open.
    pub fn accepting(&self) -> bool {
        !self.ended
    }
}

/// Encode one queued message for the wire, logging it as sent. A message that does not match the input type is logged and skipped.
fn encode_outgoing(input: &prost_reflect::MessageDescriptor, json: &str, log: &Log) -> Option<Vec<u8>> {
    match message_from_json(input.clone(), json) {
        Ok(msg) => {
            push(log, Dir::Out, json);
            Some(msg.encode_to_vec())
        }
        Err(e) => {
            push(log, Dir::Err, e);
            None
        }
    }
}

fn decode_reply(output: &prost_reflect::MessageDescriptor, bytes: &[u8]) -> String {
    match DynamicMessage::decode(output.clone(), bytes) {
        Ok(msg) => to_json(&msg),
        Err(e) => format!("<undecodable message: {e}>"),
    }
}

async fn run(
    pool: DescriptorPool,
    path: String,
    address: String,
    opts: CallOptions,
    rx: UnboundedReceiver<Option<String>>,
    session: &Session,
) -> Result<(), String> {
    let m = find_method(&pool, &path).ok_or_else(|| format!("method {path} not found in the proto"))?;
    let (input, output) = (m.input(), m.output());
    let pq: http::uri::PathAndQuery = path.parse().map_err(|e| format!("bad method path: {e}"))?;
    let log = session.log.clone();
    let outgoing = UnboundedReceiverStream::new(rx)
        .take_while(|m| std::future::ready(m.is_some()))
        .filter_map(move |m| std::future::ready(m.and_then(|json| encode_outgoing(&input, &json, &log))));
    let mut request = tonic::Request::new(outgoing);
    apply_metadata(&mut request, &opts.metadata)?;

    let mut notes = vec![];
    let connected = connect(&address, &opts.tls, &mut notes).await;
    for n in notes.into_iter().skip(1) {
        push(&session.log, Dir::Info, n);
    }
    let channel = connected?;
    push(&session.log, Dir::Info, format!("Connected to {address}"));
    let mut client = tonic::client::Grpc::new(channel);
    client.ready().await.map_err(|e| format!("connection not ready: {e}"))?;

    let mut replies = match client.streaming(request, pq, RawCodec).await {
        Ok(resp) => resp.into_inner(),
        Err(s) => {
            push(&session.log, Dir::Err, format!("{:?}: {}", s.code(), s.message()));
            return Ok(());
        }
    };
    session.open.store(true, Ordering::SeqCst);

    // Poll with a short timeout so a stop request from the UI is noticed while the server is quiet.
    while !session.stop.load(Ordering::SeqCst) {
        match tokio::time::timeout(Duration::from_millis(100), replies.message()).await {
            Err(_) => continue,
            Ok(Ok(Some(bytes))) => push(&session.log, Dir::In, decode_reply(&output, &bytes)),
            Ok(Ok(None)) => {
                push(&session.log, Dir::Info, "Server finished the call");
                break;
            }
            Ok(Err(s)) => {
                push(&session.log, Dir::Err, format!("{:?}: {}", s.code(), s.message()));
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grpc::tests::{PROTO, pool_for, start_echo_server};

    /// Wait (up to ~5 s) for a condition that the worker thread will make true.
    fn wait_for(mut cond: impl FnMut() -> bool) -> bool {
        for _ in 0..100 {
            if cond() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    fn entries(s: &GrpcStream) -> Vec<(Dir, String)> {
        s.log.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn has(s: &GrpcStream, d: Dir, text: &str) -> bool {
        entries(s)
            .iter()
            .any(|(dir, t)| std::mem::discriminant(dir) == std::mem::discriminant(&d) && t.contains(text))
    }

    #[core::prelude::v1::test]
    fn a_bidi_stream_echoes_each_message_and_ends_when_the_sending_side_does() {
        let port = start_echo_server();
        let mut s = GrpcStream::open(
            pool_for("stream-echo.proto", PROTO),
            "/t.Echo/Chat".into(),
            format!("127.0.0.1:{port}"),
            vec![],
        );
        s.send(r#"{"a":"one"}"#.into());
        s.send(r#"{"a":"two"}"#.into());
        assert!(wait_for(|| has(&s, Dir::In, "two")), "{:?}", entries(&s));
        assert!(has(&s, Dir::Out, "one"));
        assert!(has(&s, Dir::In, "one"));
        assert!(s.accepting());
        s.end();
        assert!(!s.accepting());
        s.send(r#"{"a":"late"}"#.into());
        assert!(wait_for(|| s.done.load(Ordering::SeqCst)), "{:?}", entries(&s));
        assert!(has(&s, Dir::Info, "Server finished the call"));
        assert!(!has(&s, Dir::Out, "late"), "a message sent after end is not sent");
        assert!(!s.open.load(Ordering::SeqCst));
    }

    #[core::prelude::v1::test]
    fn a_message_that_does_not_match_the_input_type_is_logged_and_skipped() {
        let port = start_echo_server();
        let mut s = GrpcStream::open(
            pool_for("stream-undecodable.proto", PROTO),
            "/t.Echo/Chat".into(),
            format!("127.0.0.1:{port}"),
            vec![],
        );
        s.send("not json".into());
        s.send(r#"{"a":"fine"}"#.into());
        assert!(wait_for(|| has(&s, Dir::In, "fine")), "{:?}", entries(&s));
        assert!(has(&s, Dir::Err, "request JSON"));
        assert!(!has(&s, Dir::Out, "not json"));
        s.end();
    }

    #[core::prelude::v1::test]
    fn a_method_that_is_not_in_the_proto_stops_with_a_message() {
        let mut s = GrpcStream::open(
            pool_for("stream-unknown-method.proto", PROTO),
            "/t.Echo/Nope".into(),
            "127.0.0.1:1".into(),
            vec![],
        );
        assert!(wait_for(|| s.done.load(Ordering::SeqCst)));
        assert!(has(&s, Dir::Err, "method /t.Echo/Nope not found"));
        assert!(!s.open.load(Ordering::SeqCst));
        s.end();
    }

    #[core::prelude::v1::test]
    fn an_unreachable_server_is_reported_and_the_stream_closes() {
        let s = GrpcStream::open(
            pool_for("stream-unreachable.proto", PROTO),
            "/t.Echo/Chat".into(),
            "127.0.0.1:1".into(),
            vec![],
        );
        assert!(wait_for(|| s.done.load(Ordering::SeqCst)));
        assert!(has(&s, Dir::Err, "connection failed"));
        assert!(has(&s, Dir::Info, "Stream closed"));
    }

    #[core::prelude::v1::test]
    fn bad_metadata_stops_the_stream_before_connecting() {
        let s = GrpcStream::open(
            pool_for("stream-bad-metadata.proto", PROTO),
            "/t.Echo/Chat".into(),
            "127.0.0.1:1".into(),
            vec![("bad key\n".into(), "v".into())],
        );
        assert!(wait_for(|| s.done.load(Ordering::SeqCst)));
        assert!(has(&s, Dir::Err, "bad metadata key"));
        assert!(!has(&s, Dir::Info, "Connected"));
    }

    #[core::prelude::v1::test]
    fn a_stream_over_tls_notes_that_certificate_checks_are_off() {
        let (cert, key) = crate::tls::tests::self_signed();
        let port = crate::grpc::tests::start_tls_echo_server(&cert, &key, None);
        let mut s = GrpcStream::open_with(
            pool_for("stream-tls.proto", PROTO),
            "/t.Echo/Chat".into(),
            format!("https://localhost:{port}"),
            CallOptions {
                metadata: vec![("x-token".into(), "t".into())],
                tls: crate::tls::TlsSettings {
                    verify: false,
                    ..Default::default()
                },
            },
        );
        s.send(r#"{"a":"secret"}"#.into());
        assert!(wait_for(|| has(&s, Dir::In, "secret")), "{:?}", entries(&s));
        assert!(has(&s, Dir::Info, "Certificate checking is off"));
        s.end();
    }

    #[core::prelude::v1::test]
    fn a_stream_the_server_refuses_reports_its_status() {
        let port = start_echo_server();
        let mut s = GrpcStream::open(
            pool_for("stream-refused.proto", PROTO),
            "/t.Echo/FailStream".into(),
            format!("127.0.0.1:{port}"),
            vec![],
        );
        s.send("{}".into());
        s.end();
        assert!(wait_for(|| s.done.load(Ordering::SeqCst)), "{:?}", entries(&s));
        assert!(has(&s, Dir::Err, "PermissionDenied"), "{:?}", entries(&s));
    }
}
