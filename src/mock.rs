//! A tiny built-in mock HTTP server: per-collection routes, served from a background thread.
use crate::model::MockRoute;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug)]
pub struct MockServer {
    pub port: u16,
    stop: Arc<AtomicBool>,
    pub routes: Arc<Mutex<Vec<MockRoute>>>,
    /// request log (`METHOD target`), inspected by the tests
    #[cfg_attr(not(test), allow(dead_code))]
    pub hits: Arc<Mutex<Vec<String>>>,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl MockServer {
    pub fn start(port: u16, routes: Vec<MockRoute>) -> Result<MockServer, String> {
        let l = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("cannot listen on port {port}: {e}"))?;
        let port = l.local_addr().map_err(|e| e.to_string())?.port();
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let routes = Arc::new(Mutex::new(routes));
        let hits = Arc::new(Mutex::new(Vec::<String>::new()));
        let (s2, r2, h2) = (stop.clone(), routes.clone(), hits.clone());
        std::thread::spawn(move || {
            while !s2.load(Ordering::SeqCst) {
                match l.accept() {
                    Ok((conn, _)) => {
                        let (r, h) = (r2.clone(), h2.clone());
                        std::thread::spawn(move || handle(conn, r, h));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(40))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(MockServer {
            port,
            stop,
            routes,
            hits,
        })
    }
}

pub fn path_matches(pattern: &str, path: &str) -> bool {
    let p: Vec<&str> = pattern.trim_matches('/').split('/').collect();
    let q: Vec<&str> = path.trim_matches('/').split('/').collect();
    for (i, seg) in p.iter().enumerate() {
        if *seg == "*" {
            return true;
        }
        match q.get(i) {
            Some(x) if seg.starts_with(':') || seg == x => {}
            _ => return false,
        }
    }
    p.len() == q.len()
}

fn handle(mut s: TcpStream, routes: Arc<Mutex<Vec<MockRoute>>>, hits: Arc<Mutex<Vec<String>>>) {
    s.set_read_timeout(Some(Duration::from_secs(5))).ok();
    s.set_nonblocking(false).ok();
    let mut buf = [0u8; 16384];
    let n = s.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let line = req.lines().next().unwrap_or("");
    let mut it = line.split_whitespace();
    let (method, target) = (it.next().unwrap_or("GET").to_uppercase(), it.next().unwrap_or("/"));
    let path = target.split('?').next().unwrap_or("/");
    hits.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(format!("{method} {target}"));
    let found = routes
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|r| {
            r.enabled && (r.method.eq_ignore_ascii_case(&method) || r.method == "*") && path_matches(&r.path, path)
        })
        .cloned();
    let (status, ctype, body) = match found {
        Some(r) => (
            r.status,
            if r.content_type.is_empty() {
                "application/json".to_string()
            } else {
                r.content_type
            },
            r.body,
        ),
        None if method == "OPTIONS" => (204, "text/plain".into(), String::new()),
        None => (
            404,
            "application/json".into(),
            format!("{{\"error\":\"no mock route for {method} {path}\"}}"),
        ),
    };
    let _ = write!(
        s,
        "HTTP/1.1 {status} {}\r\nContent-Type: {ctype}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        crate::http::status_text(status),
        body.len(),
        body
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_routes_and_404s() {
        let route = |m: &str, p: &str, st: u16, b: &str| MockRoute {
            id: p.into(),
            method: m.into(),
            path: p.into(),
            status: st,
            body: b.into(),
            content_type: String::new(),
            enabled: true,
        };
        let srv = MockServer::start(
            0,
            vec![
                route("GET", "/users/:id", 200, "{\"ok\":true}"),
                route("POST", "/make", 201, ""),
            ],
        )
        .unwrap();
        let get = |req: &str| {
            let mut c = TcpStream::connect(("127.0.0.1", srv.port)).unwrap();
            write!(c, "{req}\r\nHost: x\r\n\r\n").unwrap();
            let mut out = String::new();
            c.read_to_string(&mut out).unwrap();
            out
        };
        assert!(get("GET /users/42?x=1 HTTP/1.1").starts_with("HTTP/1.1 200 OK"));
        assert!(get("POST /make HTTP/1.1").starts_with("HTTP/1.1 201"));
        assert!(get("GET /nope HTTP/1.1").starts_with("HTTP/1.1 404"));
        assert!(get("DELETE /users/1 HTTP/1.1").starts_with("HTTP/1.1 404"));
        assert_eq!(
            srv.hits.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(),
            4
        );
        assert!(path_matches("/a/*", "/a/b/c") && !path_matches("/a/:id", "/a/b/c"));
    }
}

#[cfg(test)]
mod more_tests;
