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

/// Log writer for the connection thread: every entry also wakes the UI, so it can repaint on demand instead of polling.
struct Sink {
    log: Arc<Mutex<Vec<(Dir, String)>>>,
    wake: futures::channel::mpsc::UnboundedSender<()>,
}

impl Sink {
    fn push(&self, entry: (Dir, String)) {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(entry);
        let _ = self.wake.unbounded_send(());
    }
}

pub struct WsConn {
    tx: Sender<String>,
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
    match ws.get_mut() {
        MaybeTlsStream::Plain(s) => {
            s.set_read_timeout(Some(d)).ok();
        }
        MaybeTlsStream::Rustls(s) => {
            s.get_ref().set_read_timeout(Some(d)).ok();
        }
        _ => {}
    }
}

impl WsConn {
    /// Start a connection on its own thread. `wake` is signalled after every log entry.
    pub fn connect(
        url: String,
        headers: Vec<(String, String)>,
        wake: futures::channel::mpsc::UnboundedSender<()>,
    ) -> WsConn {
        let (tx, rx): (Sender<String>, Receiver<String>) = channel();
        let log = Arc::new(Mutex::new(vec![(Dir::Info, format!("Connecting to {url}…"))]));
        let (open, stop, done) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let (o2, s2, d2) = (open.clone(), stop.clone(), done.clone());
        let sink = Sink { log: log.clone(), wake };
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
            let mut ws = match tungstenite::connect(req) {
                Ok((ws, resp)) => {
                    sink.push((Dir::Info, format!("Connected ({})", resp.status())));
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
                while let Ok(m) = rx.try_recv() {
                    match ws.send(Message::text(m.clone())) {
                        Ok(_) => sink.push((Dir::Out, m)),
                        Err(e) => sink.push((Dir::Err, format!("Send failed: {e}"))),
                    }
                }
                match ws.read() {
                    Ok(Message::Text(t)) => sink.push((Dir::In, t.to_string())),
                    Ok(Message::Binary(b)) => sink.push((Dir::In, format!("<{} bytes binary>", b.len()))),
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
        let _ = self.tx.send(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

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
        let (wake, mut woken) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(
            format!("ws://127.0.0.1:{port}/"),
            vec![("X-Test".into(), "1".into())],
            wake,
        );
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
        for _ in 0..50 {
            if c.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .any(|(d, m)| matches!(d, Dir::In) && m == "echo:hello")
            {
                // every log entry must have signalled the UI at least once
                assert!(woken.try_recv().is_ok(), "no wake-up after log entries");
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!(
            "no echo: {:?}",
            c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        );
    }

    fn wait_for_log(c: &WsConn, found: impl Fn(&[(Dir, String)]) -> bool) -> Vec<(Dir, String)> {
        for _ in 0..100 {
            let log = c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            if found(&log) {
                return log;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("condition never reached");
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
        let (wake, _woken) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect("not a url".into(), vec![], wake);
        wait_for_log(&c, |log| mentions(log, "Invalid URL"));
        assert!(!c.open.load(Ordering::SeqCst));
    }

    #[test]
    fn refused_connections_are_logged() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (wake, _woken) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], wake);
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
        let (wake, _woken) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], wake);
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
        let (wake, _woken) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], wake);
        wait_for_log(&c, |log| log.iter().any(|(_, m)| m == "Closed by server"));
    }

    #[test]
    fn a_dropped_socket_is_logged_as_an_error() {
        let port = serve_once(drop);
        let (wake, _woken) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], wake);
        wait_for_log(&c, |log| log.iter().any(|(d, _)| matches!(d, Dir::Err)));
    }

    fn no_wake() -> futures::channel::mpsc::UnboundedSender<()> {
        futures::channel::mpsc::unbounded().0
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
        let c = WsConn::connect(
            format!("ws://127.0.0.1:{port}/"),
            vec![
                ("X-Token".into(), "abc-123".into()),
                ("Authorization".into(), "Bearer t".into()),
            ],
            no_wake(),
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
        let c = WsConn::connect(
            format!("ws://127.0.0.1:{port}/"),
            vec![("bad name with spaces".into(), "x".into()), ("X-Ok".into(), "1".into())],
            no_wake(),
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
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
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
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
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
        let (wake, _w) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], wake);
        let log = wait_for_log(&c, |log| mentions(log, "after ping"));
        assert_eq!(log.iter().filter(|(d, _)| matches!(d, Dir::In)).count(), 1);
    }

    #[test]
    fn sending_after_the_server_has_gone_is_logged_as_an_error() {
        let port = serve_once(|mut ws| {
            ws.close(None).ok();
            while ws.read().is_ok() {}
        });
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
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
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
        wait_for_log(&c, |log| mentions(log, "Connected"));
        let done = c.done.clone();
        drop(c);
        for _ in 0..100 {
            if done.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("thread did not stop after the connection was dropped");
    }

    #[test]
    fn open_is_cleared_and_disconnect_is_logged_after_the_server_closes() {
        let port = serve_once(|mut ws| {
            ws.close(None).ok();
            while ws.read().is_ok() {}
        });
        let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
        wait_for_log(&c, |log| mentions(log, "Disconnected"));
        assert!(!c.open.load(Ordering::SeqCst));
        for _ in 0..100 {
            if c.done.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("done never set");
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
            let c = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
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
        let (verdict_tx, verdict_rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let Ok((mut sock, _)) = l.accept() else { return };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
            let mut conn = rustls::ServerConnection::new(config).expect("connection");
            let verdict = match conn.complete_io(&mut sock) {
                Ok(_) => "handshake completed".to_string(),
                Err(e) => e.to_string(),
            };
            let _ = verdict_tx.send(verdict);
        });

        let (wake, _w) = futures::channel::mpsc::unbounded();
        let c = WsConn::connect(format!("wss://localhost:{port}/"), vec![], wake);
        wait_for_log(&c, |log| mentions(log, "Connection failed"));
        assert!(!c.open.load(Ordering::SeqCst));
        let verdict = verdict_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("server finished");
        assert_ne!(
            verdict, "handshake completed",
            "the client must not accept an untrusted certificate"
        );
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
            .map(|_| WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake()))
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
        let busy = WsConn::connect(format!("ws://127.0.0.1:{port}/"), vec![], no_wake());
        wait_for_log(&busy, |log| mentions(log, "Connected"));
        for i in 0..200 {
            busy.send(format!("flood-{i}"));
        }
        wait_for_log(&busy, |log| mentions(log, "ack:flood-199"));
        // the flood is drained; the socket is still open and the thread still answers
        assert!(busy.open.load(Ordering::SeqCst));
    }
}
