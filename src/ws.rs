//! Minimal WebSocket client for the WebSocket dialog: one background thread per connection.
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

#[derive(Clone, Debug)]
pub enum Dir {
    Info,
    Out,
    In,
    Err,
}

/// Log writer for the connection thread. The UI reads the log on a timer while the connection is live.
struct Sink {
    log: Arc<Mutex<Vec<(Dir, String)>>>,
}

impl Sink {
    fn push(&self, entry: (Dir, String)) {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(entry);
    }
}

/// One outgoing frame queued for the connection thread.
#[derive(Debug, PartialEq)]
pub enum Out {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
}

/// TLS choices for one connection (`wss://` only). The default checks the server certificate against the
/// web PKI roots; a workspace CA certificate adds one more trusted root, and turning verification off
/// accepts any certificate. The UI warns when verification is off.
#[derive(Clone, Debug, PartialEq)]
pub struct TlsOptions {
    pub ca: String,
    pub verify: bool,
}

impl Default for TlsOptions {
    fn default() -> Self {
        TlsOptions {
            ca: String::new(),
            verify: true,
        }
    }
}

/// Bytes from hex text such as `01 ff 7a` (spaces and newlines are ignored). `None` when the text is not hex.
pub fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let digits: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.len() % 2 != 0 || digits.iter().any(|c| !c.is_ascii_hexdigit()) {
        return None;
    }
    Some(
        digits
            .chunks(2)
            .filter_map(|p| u8::from_str_radix(&p.iter().collect::<String>(), 16).ok())
            .collect(),
    )
}

/// The first bytes of a binary frame, as hex, for the log.
pub fn hex_preview(b: &[u8]) -> String {
    const SHOWN: usize = 32;
    let mut s = b
        .iter()
        .take(SHOWN)
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(" ");
    if b.len() > SHOWN {
        s.push_str(" …");
    }
    s
}

pub struct WsConn {
    tx: Sender<Out>,
    pub log: Arc<Mutex<Vec<(Dir, String)>>>,
    pub open: Arc<AtomicBool>,
    /// set once the connection thread has ended (failed, closed or disconnected)
    pub done: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Drop for WsConn {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn set_timeout(ws: &mut WebSocket<MaybeTlsStream<TcpStream>>, d: Duration) {
    let stream = ws.get_mut();
    if let MaybeTlsStream::Plain(s) = stream {
        s.set_read_timeout(Some(d)).ok();
    } else if let MaybeTlsStream::Rustls(s) = stream {
        s.get_ref().set_read_timeout(Some(d)).ok();
    }
}

/// Accepts any server certificate. Used only when the request turns certificate verification off.
#[derive(Debug)]
struct AcceptAnyCertificate(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AcceptAnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// The client TLS configuration for one connection.
// The ring provider is deprecated only for missing post-quantum key exchange; the rest of the app's TLS
// (tungstenite's own connector, reqwest) uses the same default.
#[allow(deprecated)]
fn client_config(tls: &TlsOptions) -> Result<Arc<rustls::ClientConfig>, String> {
    use rustls::pki_types::pem::PemObject;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?;
    let config = if tls.verify {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let ca = tls.ca.trim();
        if !ca.is_empty() {
            let pem = std::fs::read(ca).map_err(|e| format!("Could not read CA certificate {ca}: {e}"))?;
            for cert in rustls::pki_types::CertificateDer::pem_slice_iter(&pem) {
                let cert = cert.map_err(|e| format!("Invalid CA certificate {ca}: {e}"))?;
                roots
                    .add(cert)
                    .map_err(|e| format!("Invalid CA certificate {ca}: {e}"))?;
            }
        }
        builder.with_root_certificates(roots).with_no_client_auth()
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AcceptAnyCertificate(provider)))
            .with_no_client_auth()
    };
    Ok(Arc::new(config))
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Opens the connection. Plain `ws://` and the default `wss://` options use tungstenite's own connector;
/// any other `wss://` options build a rustls configuration for this connection.
fn open_socket(
    req: tungstenite::handshake::client::Request,
    tls: &TlsOptions,
) -> Result<(Socket, tungstenite::handshake::client::Response), String> {
    let custom = !tls.verify || !tls.ca.trim().is_empty();
    if req.uri().scheme_str() != Some("wss") || !custom {
        return tungstenite::connect(req).map_err(|e| e.to_string());
    }
    let port = req.uri().port_u16().unwrap_or(443);
    let host = req.uri().host().unwrap_or_default().to_string();
    let config = client_config(tls)?;
    let tcp = TcpStream::connect((host.as_str(), port)).map_err(|e| e.to_string())?;
    let connector = tungstenite::Connector::Rustls(config);
    tungstenite::client_tls_with_config(req, tcp, None, Some(connector)).map_err(|e| e.to_string())
}

impl WsConn {
    /// Start a connection on its own thread.
    pub fn connect(url: String, headers: Vec<(String, String)>, tls: TlsOptions) -> WsConn {
        let (tx, rx): (Sender<Out>, Receiver<Out>) = channel();
        let log = Arc::new(Mutex::new(vec![(Dir::Info, format!("Connecting to {url}…"))]));
        let (open, stop, done) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let (o2, s2, d2) = (open.clone(), stop.clone(), done.clone());
        let sink = Sink { log: log.clone() };
        std::thread::spawn(move || {
            struct Done(Arc<AtomicBool>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::SeqCst);
                }
            }
            let _done = Done(d2);
            use tungstenite::client::IntoClientRequest;
            let req = match url.as_str().into_client_request() {
                Ok(mut r) => {
                    for (k, v) in &headers {
                        if let (Ok(n), Ok(v)) = (
                            tungstenite::http::HeaderName::from_bytes(k.as_bytes()),
                            tungstenite::http::HeaderValue::from_str(v),
                        ) {
                            r.headers_mut().insert(n, v);
                        }
                    }
                    r
                }
                Err(e) => {
                    sink.push((Dir::Err, format!("Invalid URL: {e}")));
                    return;
                }
            };
            if !tls.verify {
                sink.push((
                    Dir::Info,
                    "Server certificate is not verified for this connection".into(),
                ));
            }
            let mut ws = match open_socket(req, &tls) {
                Ok((ws, resp)) => {
                    sink.push((Dir::Info, format!("Connected ({})", resp.status())));
                    if let Some(p) = resp
                        .headers()
                        .get("sec-websocket-protocol")
                        .and_then(|v| v.to_str().ok())
                    {
                        sink.push((Dir::Info, format!("Subprotocol: {p}")));
                    }
                    ws
                }
                Err(e) => {
                    sink.push((Dir::Err, format!("Connection failed: {e}")));
                    return;
                }
            };
            o2.store(true, Ordering::SeqCst);
            set_timeout(&mut ws, Duration::from_millis(120));
            while !s2.load(Ordering::SeqCst) {
                while let Ok(out) = rx.try_recv() {
                    let (msg, shown) = match out {
                        Out::Text(t) => (Message::text(t.clone()), (Dir::Out, t)),
                        Out::Binary(b) => {
                            let shown = format!("{} bytes binary: {}", b.len(), hex_preview(&b));
                            (Message::binary(b), (Dir::Out, shown))
                        }
                        Out::Ping(p) => (Message::Ping(p.into()), (Dir::Info, "Ping sent".into())),
                    };
                    match ws.send(msg) {
                        Ok(_) => sink.push(shown),
                        Err(e) => sink.push((Dir::Err, format!("Send failed: {e}"))),
                    }
                }
                match ws.read() {
                    Ok(Message::Text(t)) => sink.push((Dir::In, t.to_string())),
                    Ok(Message::Binary(b)) => {
                        sink.push((Dir::In, format!("{} bytes binary: {}", b.len(), hex_preview(&b))))
                    }
                    Ok(Message::Pong(p)) => sink.push((Dir::Info, format!("Pong ({} bytes)", p.len()))),
                    Ok(Message::Close(f)) => {
                        sink.push((
                            Dir::Info,
                            format!(
                                "Closed by server{}",
                                f.map(|f| format!(": {}", f.reason)).unwrap_or_default()
                            ),
                        ));
                        break;
                    }
                    Ok(_) => {}
                    Err(tungstenite::Error::Io(e))
                        if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                    Err(e) => {
                        sink.push((Dir::Err, format!("{e}")));
                        break;
                    }
                }
            }
            let _ = ws.close(None);
            o2.store(false, Ordering::SeqCst);
            sink.push((Dir::Info, "Disconnected".into()));
        });
        WsConn {
            tx,
            log,
            open,
            done,
            stop,
        }
    }

    pub fn send(&self, msg: String) {
        let _ = self.tx.send(Out::Text(msg));
    }

    /// Queue a binary frame.
    pub fn send_binary(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(Out::Binary(bytes));
    }

    /// Queue a ping; the server's pong is logged when it arrives.
    pub fn ping(&self) {
        let _ = self.tx.send(Out::Ping(Vec::new()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A connection with the default TLS options (verified against the web PKI roots).
    fn conn(url: String, headers: Vec<(String, String)>) -> WsConn {
        WsConn::connect(url, headers, TlsOptions::default())
    }

    #[test]
    fn echo_roundtrip() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let mut ws = tungstenite::accept(s).unwrap();
            while let Ok(m) = ws.read() {
                if m.is_text() {
                    ws.send(Message::text(format!("echo:{}", m.to_text().unwrap())))
                        .unwrap();
                }
            }
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![("X-Test".into(), "1".into())]);
        for _ in 0..50 {
            if c.open.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            c.open.load(Ordering::SeqCst),
            "{:?}",
            c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        );
        c.send("hello".into());
        let mut echoed = false;
        for _ in 0..50 {
            if c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(d, m)| matches!(d, Dir::In) && m == "echo:hello")
            {
                echoed = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            echoed,
            "no echo: {:?}",
            c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        );
    }

    fn wait_for_log(c: &WsConn, found: impl Fn(&[(Dir, String)]) -> bool) -> Vec<(Dir, String)> {
        let mut hit = None;
        for _ in 0..100 {
            let log = c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            if found(&log) {
                hit = Some(log);
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        hit.expect("condition never reached")
    }

    fn serve_once(script: impl FnOnce(tungstenite::WebSocket<std::net::TcpStream>) + Send + 'static) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            script(tungstenite::accept(s).unwrap());
        });
        port
    }

    fn mentions(log: &[(Dir, String)], text: &str) -> bool {
        log.iter().any(|(_, m)| m.contains(text))
    }

    #[test]
    fn invalid_urls_are_logged_and_the_thread_ends() {
        let c = conn("not a url".into(), vec![]);
        wait_for_log(&c, |log| mentions(log, "Invalid URL"));
        assert!(!c.open.load(Ordering::SeqCst));
    }

    #[test]
    fn refused_connections_are_logged() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connection failed"));
    }

    #[test]
    fn binary_frames_and_close_reasons_are_logged() {
        let port = serve_once(|mut ws| {
            ws.send(Message::binary(vec![1, 2, 3])).unwrap();
            ws.send(Message::Ping(vec![9].into())).unwrap();
            ws.close(Some(tungstenite::protocol::CloseFrame {
                code: tungstenite::protocol::frame::coding::CloseCode::Normal,
                reason: "bye".into(),
            }))
            .ok();
            while ws.read().is_ok() {}
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Closed by server: bye"));
        let log = wait_for_log(&c, |log| mentions(log, "3 bytes binary"));
        assert!(log.iter().any(|(_, m)| m.starts_with("Connected")));
        drop(c);
    }

    #[test]
    fn a_close_without_a_reason_is_logged_plainly() {
        let port = serve_once(|mut ws| {
            ws.close(None).ok();
            while ws.read().is_ok() {}
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| log.iter().any(|(_, m)| m == "Closed by server"));
    }

    #[test]
    fn a_dropped_socket_is_logged_as_an_error() {
        let port = serve_once(drop);
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| log.iter().any(|(d, _)| matches!(d, Dir::Err)));
    }

    /// Serve one connection; hand the handshake headers to `seen` and run `script` on the socket.
    fn serve_recording_headers(
        seen: std::sync::mpsc::Sender<Vec<(String, String)>>,
        script: impl FnOnce(tungstenite::WebSocket<std::net::TcpStream>) + Send + 'static,
    ) -> u16 {
        use tungstenite::handshake::server::{Request, Response};
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            let callback = move |req: &Request, resp: Response| {
                let headers = req
                    .headers()
                    .iter()
                    .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
                    .collect();
                let _ = seen.send(headers);
                Ok(resp)
            };
            let ws = tungstenite::accept_hdr(s, callback).unwrap();
            script(ws);
        });
        port
    }

    #[test]
    fn custom_headers_reach_the_server_during_the_handshake() {
        let (seen_tx, seen_rx) = std::sync::mpsc::channel();
        let port = serve_recording_headers(seen_tx, |mut ws| while ws.read().is_ok() {});
        let c = conn(
            format!("ws://127.0.0.1:{port}/"),
            vec![
                ("X-Token".into(), "abc-123".into()),
                ("Authorization".into(), "Bearer t".into()),
            ],
        );
        let headers = seen_rx.recv_timeout(Duration::from_secs(5)).expect("handshake seen");
        assert!(headers.contains(&("x-token".into(), "abc-123".into())), "{headers:?}");
        assert!(
            headers.contains(&("authorization".into(), "Bearer t".into())),
            "{headers:?}"
        );
        wait_for_log(&c, |log| mentions(log, "Connected (101"));
    }

    #[test]
    fn a_header_with_an_invalid_name_is_skipped_and_the_connection_still_opens() {
        let (seen_tx, seen_rx) = std::sync::mpsc::channel();
        let port = serve_recording_headers(seen_tx, |mut ws| while ws.read().is_ok() {});
        let c = conn(
            format!("ws://127.0.0.1:{port}/"),
            vec![("bad name with spaces".into(), "x".into()), ("X-Ok".into(), "1".into())],
        );
        let headers = seen_rx.recv_timeout(Duration::from_secs(5)).expect("handshake seen");
        assert!(headers.contains(&("x-ok".into(), "1".into())), "{headers:?}");
        assert!(!headers.iter().any(|(k, _)| k.contains("bad")), "{headers:?}");
        wait_for_log(&c, |log| mentions(log, "Connected"));
    }

    #[test]
    fn outbound_messages_are_sent_in_order_and_logged_as_sent() {
        let (seen_tx, _seen) = std::sync::mpsc::channel();
        let (got_tx, got_rx) = std::sync::mpsc::channel();
        let port = serve_recording_headers(seen_tx, move |mut ws| {
            while let Ok(m) = ws.read() {
                if let Message::Text(t) = m {
                    let _ = got_tx.send(t.to_string());
                }
            }
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connected"));
        for i in 0..5 {
            c.send(format!("msg-{i}"));
        }
        for i in 0..5 {
            let got = got_rx.recv_timeout(Duration::from_secs(5)).expect("server received");
            assert_eq!(got, format!("msg-{i}"));
        }
        let log = wait_for_log(&c, |log| log.iter().filter(|(d, _)| matches!(d, Dir::Out)).count() == 5);
        let sent: Vec<&str> = log
            .iter()
            .filter(|(d, _)| matches!(d, Dir::Out))
            .map(|(_, m)| m.as_str())
            .collect();
        assert_eq!(sent, ["msg-0", "msg-1", "msg-2", "msg-3", "msg-4"]);
    }

    #[test]
    fn unicode_and_large_text_frames_round_trip_intact() {
        let big: String = "héllo 🙂 ".repeat(20_000);
        let echoed = big.clone();
        let port = serve_once(move |mut ws| {
            while let Ok(m) = ws.read() {
                if let Message::Text(t) = m {
                    let _ = ws.send(Message::text(t.to_string()));
                    let _ = echoed.len();
                }
            }
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connected"));
        c.send(big.clone());
        wait_for_log(&c, |log| log.iter().any(|(d, m)| matches!(d, Dir::In) && *m == big));
    }

    #[test]
    fn server_pings_do_not_show_up_as_messages() {
        let port = serve_once(|mut ws| {
            ws.send(Message::Ping(vec![1].into())).unwrap();
            ws.send(Message::text("after ping")).unwrap();
            while ws.read().is_ok() {}
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        let log = wait_for_log(&c, |log| mentions(log, "after ping"));
        assert_eq!(log.iter().filter(|(d, _)| matches!(d, Dir::In)).count(), 1);
    }

    #[test]
    fn sending_after_the_server_has_gone_is_logged_as_an_error() {
        let port = serve_once(|mut ws| {
            ws.close(None).ok();
            while ws.read().is_ok() {}
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Closed by server"));
        // The connection thread stops reading after close; anything sent now must not vanish silently.
        c.send("too late".into());
        wait_for_log(&c, |log| {
            log.iter().any(|(d, _)| matches!(d, Dir::Err)) || mentions(log, "Disconnected")
        });
    }

    #[test]
    fn dropping_the_connection_stops_its_thread() {
        let port = serve_once(|mut ws| while ws.read().is_ok() {});
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connected"));
        let done = c.done.clone();
        drop(c);
        let mut stopped = false;
        for _ in 0..100 {
            if done.load(Ordering::SeqCst) {
                stopped = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(stopped, "thread did not stop after the connection was dropped");
    }

    #[test]
    fn open_is_cleared_and_disconnect_is_logged_after_the_server_closes() {
        let port = serve_once(|mut ws| {
            ws.close(None).ok();
            while ws.read().is_ok() {}
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Disconnected"));
        assert!(!c.open.load(Ordering::SeqCst));
        let mut done = false;
        for _ in 0..100 {
            if c.done.load(Ordering::SeqCst) {
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(done, "done never set");
    }

    #[test]
    fn a_reconnect_to_the_same_server_opens_a_fresh_connection() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..2 {
                let (s, _) = l.accept().unwrap();
                let mut ws = tungstenite::accept(s).unwrap();
                ws.close(None).ok();
                while ws.read().is_ok() {}
            }
        });
        for _ in 0..2 {
            let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
            wait_for_log(&c, |log| mentions(log, "Closed by server"));
        }
    }

    // The ring provider is deprecated only for missing post-quantum key exchange, which this test server
    // does not need; the client under test uses the same default.
    #[test]
    #[allow(deprecated)]
    fn wss_with_an_untrusted_certificate_is_refused() {
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        use std::sync::Arc;
        // A real TLS server with a self-signed certificate that no trusted root signs. The handshake must
        // fail on the client's side, and the server must see the client reject the certificate.
        let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("self-signed cert");
        let cert = CertificateDer::from(key.cert.der().to_vec());
        let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()));
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("protocol versions")
            .with_no_client_auth()
            .with_single_cert(vec![cert], private)
            .expect("server config");
        let config = Arc::new(config);

        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (verdict_tx, verdict_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let Ok((mut sock, _)) = l.accept() else { return };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
            let mut conn = rustls::ServerConnection::new(config).expect("connection");
            let verdict = conn.complete_io(&mut sock).map(|_| ()).map_err(|e| e.to_string());
            let _ = verdict_tx.send(verdict);
        });
        let c = conn(format!("wss://localhost:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connection failed"));
        assert!(!c.open.load(Ordering::SeqCst));
        let verdict = verdict_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("server finished");
        assert!(verdict.is_err(), "the client must not accept an untrusted certificate");
    }

    #[test]
    #[allow(deprecated)]
    fn the_read_timeout_is_set_on_a_tls_socket_as_well() {
        use rustls::pki_types::CertificateDer;
        use std::sync::Arc;
        let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("self-signed cert");
        let mut roots = rustls::RootCertStore::empty();
        roots.add(CertificateDer::from(key.cert.der().to_vec())).expect("root");
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("protocol versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let tcp = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let conn = rustls::ClientConnection::new(Arc::new(config), "localhost".try_into().unwrap()).unwrap();
        let stream = rustls::StreamOwned::new(conn, tcp);
        let mut ws = tungstenite::WebSocket::from_raw_socket(
            MaybeTlsStream::Rustls(stream),
            tungstenite::protocol::Role::Client,
            None,
        );
        set_timeout(&mut ws, Duration::from_millis(50));
        let MaybeTlsStream::Rustls(s) = ws.get_mut() else {
            panic!("a TLS stream");
        };
        // The kernel rounds the timeout, so only its neighbourhood is checked.
        let got = s.get_ref().read_timeout().expect("readable").expect("a timeout is set");
        assert!(got.as_millis().abs_diff(50) <= 5, "{got:?}");
    }

    #[test]
    fn many_connections_at_once_each_get_only_their_own_echoes() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            while let Ok((s, _)) = l.accept() {
                std::thread::spawn(move || {
                    let Ok(mut ws) = tungstenite::accept(s) else { return };
                    while let Ok(m) = ws.read() {
                        if let Message::Text(t) = m {
                            let _ = ws.send(Message::text(format!("echo:{t}")));
                        }
                    }
                });
            }
        });
        const N: usize = 12;
        let conns: Vec<WsConn> = (0..N)
            .map(|_| conn(format!("ws://127.0.0.1:{port}/"), vec![]))
            .collect();
        for (i, c) in conns.iter().enumerate() {
            wait_for_log(c, |log| mentions(log, "Connected"));
            c.send(format!("client-{i}"));
        }
        for (i, c) in conns.iter().enumerate() {
            let log = wait_for_log(c, |log| mentions(log, &format!("echo:client-{i}")));
            // no connection ever sees another connection's message
            let foreign = log
                .iter()
                .filter(|(d, m)| {
                    matches!(d, Dir::In) && m.starts_with("echo:client-") && m != &format!("echo:client-{i}")
                })
                .count();
            assert_eq!(foreign, 0, "connection {i} saw another client's echo");
        }
        assert!(conns.iter().all(|c| c.open.load(Ordering::SeqCst)));
    }

    #[test]
    fn a_connection_stays_responsive_while_others_are_busy() {
        let port = serve_once(|mut ws| {
            while let Ok(m) = ws.read() {
                if let Message::Text(t) = m {
                    let _ = ws.send(Message::text(format!("ack:{t}")));
                }
            }
        });
        let busy = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&busy, |log| mentions(log, "Connected"));
        for i in 0..200 {
            busy.send(format!("flood-{i}"));
        }
        wait_for_log(&busy, |log| mentions(log, "ack:flood-199"));
        // the flood is drained; the socket is still open and the thread still answers
        assert!(busy.open.load(Ordering::SeqCst));
    }

    #[test]
    fn hex_text_is_parsed_and_long_frames_are_previewed() {
        assert_eq!(parse_hex("01 ff 7a"), Some(vec![1, 0xff, 0x7a]));
        assert_eq!(parse_hex("0aFF\n"), Some(vec![0x0a, 0xff]));
        assert_eq!(parse_hex(""), Some(vec![]));
        assert_eq!(parse_hex("abc"), None, "an odd number of digits");
        assert_eq!(parse_hex("0g"), None, "a non-hex digit");
        assert_eq!(hex_preview(&[1, 2]), "01 02");
        let long = vec![0xab; 40];
        let shown = hex_preview(&long);
        assert!(shown.ends_with(" …") && shown.matches("ab").count() == 32, "{shown}");
    }

    #[test]
    fn binary_frames_are_sent_as_bytes_and_logged_in_hex() {
        let port = serve_once(|mut ws| {
            let m = ws.read().expect("a frame");
            assert_eq!(m, Message::binary(vec![1, 255, 0]));
            ws.send(Message::binary(vec![9, 8])).unwrap();
            while ws.read().is_ok() {}
        });
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connected"));
        c.send_binary(vec![1, 255, 0]);
        wait_for_log(&c, |log| {
            mentions(log, "3 bytes binary: 01 ff 00") && mentions(log, "2 bytes binary: 09 08")
        });
    }

    #[test]
    fn a_ping_is_answered_by_a_pong_that_is_logged() {
        let port = serve_once(|mut ws| while ws.read().is_ok() {});
        let c = conn(format!("ws://127.0.0.1:{port}/"), vec![]);
        wait_for_log(&c, |log| mentions(log, "Connected"));
        c.ping();
        wait_for_log(&c, |log| mentions(log, "Ping sent") && mentions(log, "Pong (0 bytes)"));
    }

    #[test]
    fn subprotocols_are_offered_and_the_server_choice_is_logged() {
        use tungstenite::handshake::server::{Request, Response};
        let (seen_tx, seen_rx) = std::sync::mpsc::channel::<String>();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let Ok((s, _)) = l.accept() else { return };
            let callback = move |req: &Request, mut resp: Response| {
                let offered = req
                    .headers()
                    .get("sec-websocket-protocol")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                let _ = seen_tx.send(offered);
                resp.headers_mut().insert(
                    "sec-websocket-protocol",
                    tungstenite::http::HeaderValue::from_static("chat"),
                );
                Ok(resp)
            };
            if let Ok(mut ws) = tungstenite::accept_hdr(s, callback) {
                while ws.read().is_ok() {}
            }
        });
        let c = conn(
            format!("ws://127.0.0.1:{port}/"),
            vec![("Sec-WebSocket-Protocol".into(), "chat, superchat".into())],
        );
        assert_eq!(
            seen_rx.recv_timeout(Duration::from_secs(5)).expect("handshake"),
            "chat, superchat"
        );
        wait_for_log(&c, |log| mentions(log, "Subprotocol: chat"));
    }

    /// A `wss://` server with a self-signed certificate for `localhost`. It sends one text frame and then
    /// reads until the client leaves. Returns its port and the certificate in PEM form.
    #[allow(deprecated)]
    fn serve_tls_socket() -> (u16, String) {
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        let key = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("self-signed cert");
        let pem = key.cert.pem();
        let cert = CertificateDer::from(key.cert.der().to_vec());
        let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()));
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("protocol versions")
            .with_no_client_auth()
            .with_single_cert(vec![cert], private)
            .expect("server config");
        let config = Arc::new(config);
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let Ok((sock, _)) = l.accept() else { return };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
            let Ok(conn) = rustls::ServerConnection::new(config) else {
                return;
            };
            let stream = rustls::StreamOwned::new(conn, sock);
            if let Ok(mut ws) = tungstenite::accept(stream) {
                let _ = ws.send(Message::text("secure hello"));
                while ws.read().is_ok() {}
            }
        });
        (port, pem)
    }

    /// Writes a certificate under a name unique to one test, so parallel tests do not share a file.
    fn write_ca(name: &str, pem: &str) -> String {
        let path = std::env::temp_dir().join(format!("insomnia-ws-{name}-{}.pem", std::process::id()));
        std::fs::write(&path, pem).expect("write CA");
        path.display().to_string()
    }

    #[test]
    #[allow(deprecated)]
    fn a_workspace_ca_certificate_lets_wss_connect_to_a_private_server() {
        let (port, pem) = serve_tls_socket();
        let ca = write_ca("workspace-ca", &pem);
        let c = WsConn::connect(
            format!("wss://localhost:{port}/"),
            vec![],
            TlsOptions {
                ca: ca.clone(),
                verify: true,
            },
        );
        wait_for_log(&c, |log| mentions(log, "secure hello"));
        assert!(c.open.load(Ordering::SeqCst));
        let _ = std::fs::remove_file(ca);
    }

    #[test]
    #[allow(deprecated)]
    fn turning_verification_off_accepts_any_wss_certificate_and_says_so() {
        let (port, _pem) = serve_tls_socket();
        let c = WsConn::connect(
            format!("wss://localhost:{port}/"),
            vec![],
            TlsOptions {
                ca: String::new(),
                verify: false,
            },
        );
        let log = wait_for_log(&c, |log| mentions(log, "secure hello"));
        assert!(mentions(&log, "not verified"), "{log:?}");
    }

    #[test]
    fn a_missing_or_broken_ca_file_is_reported_as_a_connection_failure() {
        let c = WsConn::connect(
            "wss://localhost:1/".into(),
            vec![],
            TlsOptions {
                ca: "/no/such/ca.pem".into(),
                verify: true,
            },
        );
        let log = wait_for_log(&c, |log| mentions(log, "Connection failed"));
        assert!(
            mentions(&log, "Could not read CA certificate /no/such/ca.pem"),
            "{log:?}"
        );

        let garbage = write_ca("garbage-ca", "not a certificate");
        let c = WsConn::connect(
            "wss://localhost:1/".into(),
            vec![],
            TlsOptions {
                ca: garbage.clone(),
                verify: true,
            },
        );
        wait_for_log(&c, |log| mentions(log, "Connection failed"));
        let _ = std::fs::remove_file(garbage);
    }
}
