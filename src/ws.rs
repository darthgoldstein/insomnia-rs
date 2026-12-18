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
}
