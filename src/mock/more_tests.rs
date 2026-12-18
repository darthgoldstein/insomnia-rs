//! Mock server behaviour: route precedence, method and path matching, CORS preflight, content types,
//! malformed requests, port handling, and many connections at once.

use super::*;

fn route(method: &str, path: &str, status: u16, body: &str) -> MockRoute {
    MockRoute {
        id: format!("{method}{path}"),
        method: method.into(),
        path: path.into(),
        status,
        body: body.into(),
        content_type: String::new(),
        enabled: true,
    }
}

/// Send one raw request and read the whole response.
fn exchange(port: u16, raw: &str) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    c.set_read_timeout(Some(Duration::from_secs(5))).ok();
    c.write_all(raw.as_bytes()).expect("write");
    let mut out = String::new();
    let _ = c.read_to_string(&mut out);
    out
}

fn get(port: u16, target: &str) -> String {
    exchange(port, &format!("GET {target} HTTP/1.1\r\nHost: t\r\n\r\n"))
}

fn status_line(response: &str) -> &str {
    response.lines().next().unwrap_or("")
}

#[test]
fn the_first_matching_route_wins() {
    let srv = MockServer::start(
        0,
        vec![
            route("GET", "/items/:id", 200, "specific"),
            route("GET", "/items/*", 202, "catch-all"),
        ],
    )
    .expect("start");
    assert!(get(srv.port, "/items/7").ends_with("specific"));
    assert!(status_line(&get(srv.port, "/items/7/deep")).contains("202"));
}

#[test]
fn disabled_routes_are_skipped_and_the_next_one_answers() {
    let mut off = route("GET", "/thing", 200, "off");
    off.enabled = false;
    let srv = MockServer::start(0, vec![off, route("GET", "/thing", 201, "on")]).expect("start");
    let resp = get(srv.port, "/thing");
    assert!(status_line(&resp).contains("201"));
    assert!(resp.ends_with("on"));
}

#[test]
fn a_disabled_route_alone_gives_a_404() {
    let mut off = route("GET", "/thing", 200, "off");
    off.enabled = false;
    let srv = MockServer::start(0, vec![off]).expect("start");
    assert!(status_line(&get(srv.port, "/thing")).contains("404"));
}

#[test]
fn methods_are_matched_case_insensitively_and_star_matches_any_method() {
    let srv = MockServer::start(0, vec![route("post", "/a", 201, ""), route("*", "/any", 203, "")]).expect("start");
    assert!(status_line(&exchange(srv.port, "POST /a HTTP/1.1\r\n\r\n")).contains("201"));
    assert!(status_line(&exchange(srv.port, "PATCH /any HTTP/1.1\r\n\r\n")).contains("203"));
    assert!(status_line(&exchange(srv.port, "GET /a HTTP/1.1\r\n\r\n")).contains("404"));
}

#[test]
fn query_strings_do_not_affect_route_matching_but_are_logged() {
    let srv = MockServer::start(0, vec![route("GET", "/search", 200, "found")]).expect("start");
    assert!(get(srv.port, "/search?q=rust&page=2").ends_with("found"));
    let hits = srv.hits.lock().unwrap().clone();
    assert!(hits.iter().any(|h| h == "GET /search?q=rust&page=2"), "{hits:?}");
}

#[test]
fn options_preflight_gets_204_with_cors_headers() {
    let srv = MockServer::start(0, vec![]).expect("start");
    let resp = exchange(srv.port, "OPTIONS /anything HTTP/1.1\r\nHost: t\r\n\r\n");
    assert!(status_line(&resp).contains("204"));
    assert!(resp.contains("Access-Control-Allow-Origin: *"));
    assert!(resp.contains("Access-Control-Allow-Methods: *"));
    assert!(resp.contains("Access-Control-Allow-Headers: *"));
}

#[test]
fn every_response_carries_cors_headers_even_for_404s() {
    let srv = MockServer::start(0, vec![]).expect("start");
    let resp = get(srv.port, "/missing");
    assert!(status_line(&resp).contains("404"));
    assert!(resp.contains("Access-Control-Allow-Origin: *"));
    assert!(resp.contains("no mock route for GET /missing"));
}

#[test]
fn content_type_defaults_to_json_and_can_be_overridden() {
    let mut plain = route("GET", "/text", 200, "hello");
    plain.content_type = "text/plain".into();
    let srv = MockServer::start(0, vec![route("GET", "/json", 200, "{}"), plain]).expect("start");
    assert!(get(srv.port, "/json").contains("Content-Type: application/json"));
    assert!(get(srv.port, "/text").contains("Content-Type: text/plain"));
}

#[test]
fn content_length_matches_the_body() {
    let srv = MockServer::start(0, vec![route("GET", "/b", 200, "héllo")]).expect("start");
    let resp = get(srv.port, "/b");
    assert!(resp.contains(&format!("Content-Length: {}", "héllo".len())));
}

#[test]
fn a_garbage_request_is_answered_without_crashing_the_server() {
    let srv = MockServer::start(0, vec![route("GET", "/ok", 200, "fine")]).expect("start");
    let _ = exchange(srv.port, "\u{0}\u{1}\u{2} not http at all");
    let _ = exchange(srv.port, "");
    assert!(
        get(srv.port, "/ok").ends_with("fine"),
        "server still serves after bad input"
    );
}

#[test]
fn a_busy_port_is_reported_not_panicked_on() {
    let blocker = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = blocker.local_addr().expect("addr").port();
    let err = MockServer::start(port, vec![]).err().expect("second listener fails");
    assert!(err.contains(&format!("cannot listen on port {port}")), "{err}");
}

#[test]
fn dropping_the_server_frees_its_port() {
    let srv = MockServer::start(0, vec![route("GET", "/x", 200, "")]).expect("start");
    let port = srv.port;
    drop(srv);
    for _ in 0..40 {
        if std::net::TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("port {port} was not released after the server was dropped");
}

#[test]
fn many_concurrent_connections_are_all_answered() {
    let srv = MockServer::start(0, vec![route("GET", "/n/:n", 200, "ok")]).expect("start");
    let port = srv.port;
    let handles: Vec<_> = (0..40)
        .map(|i| std::thread::spawn(move || get(port, &format!("/n/{i}"))))
        .collect();
    let answered = handles
        .into_iter()
        .map(|h| h.join().expect("client thread"))
        .filter(|r| r.starts_with("HTTP/1.1 200") && r.ends_with("ok"))
        .count();
    assert_eq!(answered, 40);
    assert_eq!(srv.hits.lock().unwrap().len(), 40);
}

#[test]
fn a_stalled_client_does_not_block_other_clients() {
    let srv = MockServer::start(0, vec![route("GET", "/ok", 200, "fine")]).expect("start");
    // Open a connection and send nothing: the server must keep serving others meanwhile.
    let _stalled = TcpStream::connect(("127.0.0.1", srv.port)).expect("connect");
    let started = std::time::Instant::now();
    assert!(get(srv.port, "/ok").ends_with("fine"));
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "other clients were not held up"
    );
}
