//! Engine benchmarks: the parts of insomnia-rs that do the work behind the window, driven through the library's
//! public API against servers started here on 127.0.0.1.
//!
//! Run one case per process, so each measurement starts cold and its peak memory is its own:
//!
//!     cargo bench --bench engine -- <case>
//!
//! Each run prints one line of JSON, `{"case": …, "metrics": {name: value}}`. `bench/run.py` runs every case
//! after a warm-up, ten times, and records the median, p95 and spread. `cargo bench --bench engine -- list` names
//! the cases.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use insomnia_rs::http::{Prepared, PreparedBody, Tls};
use insomnia_rs::model::{self, Settings};
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const CASES: &[&str] = &[
    "send_1",
    "send_100",
    "send_1000",
    "throughput",
    "response_10mb",
    "response_100mb",
    "response_1gb",
    "collection_1k",
    "collection_10k",
    "collection_50k",
    "codegen",
    "script",
    "websocket",
    "grpc",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--bench").collect();
    // Scripts run in a worker started from the current executable, as in the app.
    if args.first().map(String::as_str) == Some(insomnia_rs::sandbox::WORKER_FLAG) {
        let code = insomnia_rs::sandbox::worker_main(&mut std::io::stdin().lock(), &mut std::io::stdout().lock());
        std::process::exit(code);
    }
    match args.first().map(String::as_str) {
        None | Some("list") => {
            for c in CASES {
                println!("{c}");
            }
        }
        Some("make-data") => {
            let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10_000);
            let path = args.get(2).expect("make-data <requests> <data.json path>");
            make_data(n, std::path::Path::new(path));
        }
        Some(case) => {
            let metrics = run_case(case);
            println!("{}", json!({ "case": case, "metrics": metrics }));
        }
    }
}

fn run_case(case: &str) -> Map<String, Value> {
    let mut m = Map::new();
    match case {
        "send_1" | "send_100" | "send_1000" => {
            let n: usize = case[5..].parse().unwrap();
            let port = serve_http();
            let t = Instant::now();
            for _ in 0..n {
                let r = send(port, "/small");
                assert_eq!(r.status, 200, "{:?}", r.error);
            }
            m.insert("total_ms".into(), ms(t.elapsed()));
            m.insert("per_request_ms".into(), json!(secs(t.elapsed()) * 1000.0 / n as f64));
        }
        "throughput" => {
            let port = serve_http();
            let (threads, each) = (8, 125);
            let t = Instant::now();
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    std::thread::spawn(move || {
                        for _ in 0..each {
                            assert_eq!(send(port, "/small").status, 200);
                        }
                    })
                })
                .collect();
            for h in handles {
                h.join().unwrap();
            }
            m.insert(
                "requests_per_s".into(),
                json!((threads * each) as f64 / secs(t.elapsed())),
            );
        }
        "response_10mb" | "response_100mb" | "response_1gb" => {
            let bytes: u64 = match case {
                "response_10mb" => 10 << 20,
                "response_100mb" => 100 << 20,
                _ => 1 << 30,
            };
            let port = serve_http();
            let t = Instant::now();
            let r = send(port, &format!("/bytes/{bytes}"));
            assert_eq!(r.size as u64, bytes, "{:?}", r.error);
            m.insert("receive_ms".into(), ms(t.elapsed()));
            m.insert("mb_per_s".into(), json!(bytes as f64 / 1_048_576.0 / secs(t.elapsed())));
            m.insert("peak_rss_mb".into(), json!(peak_rss_mb()));
            if let Some(f) = &r.body_file {
                let _ = std::fs::remove_file(f);
            }
        }
        "collection_1k" | "collection_10k" | "collection_50k" => {
            let n = match case {
                "collection_1k" => 1_000,
                "collection_10k" => 10_000,
                _ => 50_000,
            };
            let text = insomnia_export(n);
            let t = Instant::now();
            let ws = insomnia_rs::io::import_any(&text).unwrap();
            m.insert("import_ms".into(), ms(t.elapsed()));
            let t = Instant::now();
            let out = insomnia_rs::io::export_workspace(&ws[0]);
            m.insert("export_ms".into(), ms(t.elapsed()));
            assert!(out.len() > n * 50);
            let dir = scratch(case);
            let path = dir.join("data.json");
            let data = model::Data {
                workspaces: ws,
                ..Default::default()
            };
            let store = model::secrets::Memory::default();
            let t = Instant::now();
            data.save_with(&path, &store);
            m.insert("save_ms".into(), ms(t.elapsed()));
            let t = Instant::now();
            let loaded = model::load_from(&path);
            m.insert("load_ms".into(), ms(t.elapsed()));
            assert!(matches!(loaded, model::LoadResult::Loaded(_)));
            m.insert("peak_rss_mb".into(), json!(peak_rss_mb()));
            clear(&dir);
        }
        "codegen" => {
            let p = prepared(9, "/small");
            let rounds = 200;
            let t = Instant::now();
            for _ in 0..rounds {
                for lang in 0..insomnia_rs::codegen::LANGS.len() {
                    std::hint::black_box(insomnia_rs::codegen::generate(lang, &p));
                }
            }
            let each = secs(t.elapsed()) * 1e6 / (rounds * insomnia_rs::codegen::LANGS.len()) as f64;
            m.insert("per_snippet_us".into(), json!(each));
        }
        "script" => {
            let input = json!({
                "request": insomnia_rs::script::request_json("http://127.0.0.1/a", "POST", &[], "{\"a\":1}"),
                "environment": {"token": "t"}
            });
            let code = "const body = JSON.parse(insomnia.request.body.raw || '{}');\n\
                        insomnia.request.headers.add({key: 'X-Sig', value: String(body.a * 2)});\n\
                        insomnia.environment.set('seen', Date.now());\n\
                        insomnia.test('has token', () => insomnia.expect(insomnia.environment.get('token')).to.equal('t'));";
            let rounds = 20;
            let t = Instant::now();
            for _ in 0..rounds {
                let out = insomnia_rs::script::run(code, &input);
                assert!(out.error.is_none(), "{:?}", out.error);
            }
            m.insert(
                "per_script_ms".into(),
                json!(secs(t.elapsed()) * 1000.0 / rounds as f64),
            );
        }
        "websocket" => {
            let port = serve_ws();
            let c = insomnia_rs::ws::WsConn::connect(format!("ws://127.0.0.1:{port}"), vec![], Default::default());
            let deadline = Instant::now() + Duration::from_secs(10);
            while !c.open.load(std::sync::atomic::Ordering::SeqCst) {
                assert!(Instant::now() < deadline, "connected");
                std::thread::sleep(Duration::from_millis(2));
            }
            let n = 4_000;
            let t = Instant::now();
            for i in 0..n {
                c.send(format!("m{i}"));
            }
            let last = format!("m{}", n - 1);
            loop {
                let done = c
                    .log
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|(d, s)| matches!(d, insomnia_rs::ws::Dir::In) && *s == last);
                if done {
                    break;
                }
                assert!(t.elapsed() < Duration::from_secs(60), "echoes arrived");
                std::thread::sleep(Duration::from_millis(1));
            }
            m.insert("round_trips_per_s".into(), json!(n as f64 / secs(t.elapsed())));
        }
        "grpc" => {
            let port = serve_grpc();
            let file = scratch("grpc").join("t.proto");
            std::fs::write(&file, PROTO).unwrap();
            let (pool, _) = insomnia_rs::grpc::load_proto(file.to_str().unwrap()).unwrap();
            let n = 200;
            let t = Instant::now();
            for _ in 0..n {
                let r = insomnia_rs::grpc::call_with(
                    pool.clone(),
                    "/t.Echo/Say".into(),
                    format!("http://127.0.0.1:{port}"),
                    r#"{"a":"hello"}"#.into(),
                    Default::default(),
                    Default::default(),
                )
                .unwrap();
                assert_eq!(r.status, "Ok", "{}", r.detail);
            }
            m.insert("calls_per_s".into(), json!(n as f64 / secs(t.elapsed())));
        }
        other => panic!("unknown case {other}; `list` names them"),
    }
    m
}

fn secs(d: Duration) -> f64 {
    d.as_secs_f64()
}

fn ms(d: Duration) -> Value {
    json!(d.as_secs_f64() * 1000.0)
}

/// The process's peak resident memory so far, in MiB (Linux).
fn peak_rss_mb() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("insomnia-bench-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Delete the files in a scratch folder (data.json and its backups), then the folder.
fn clear(dir: &std::path::Path) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(f.path());
    }
    let _ = std::fs::remove_dir(dir);
}

fn prepared(headers: usize, path: &str) -> Prepared {
    Prepared {
        method: "GET".into(),
        url: format!("http://127.0.0.1:1{path}"),
        headers: (0..headers).map(|i| (format!("X-H{i}"), format!("v{i}"))).collect(),
        body: PreparedBody::None,
        digest: None,
        oauth: None,
    }
}

fn send(port: u16, path: &str) -> insomnia_rs::http::Response {
    let mut p = prepared(2, path);
    p.url = format!("http://127.0.0.1:{port}{path}");
    insomnia_rs::http::send(
        p,
        &Settings::default(),
        vec![],
        true,
        Tls::default(),
        &insomnia_rs::platform::System,
    )
}

/// A minimal HTTP/1.1 server: `/small` answers `ok`, `/bytes/N` streams N zero bytes. One thread per connection.
fn serve_http() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || handle_http(s));
        }
    });
    port
}

fn handle_http(s: TcpStream) {
    let mut reader = BufReader::new(s.try_clone().unwrap());
    let mut out = s;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
        loop {
            let mut h = String::new();
            if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                break;
            }
        }
        let len: u64 = path.strip_prefix("/bytes/").and_then(|n| n.parse().ok()).unwrap_or(2);
        let head =
            format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {len}\r\n\r\n");
        if out.write_all(head.as_bytes()).is_err() {
            return;
        }
        if path.starts_with("/bytes/") {
            let chunk = vec![0u8; 1 << 20];
            let mut left = len;
            while left > 0 {
                let n = left.min(chunk.len() as u64) as usize;
                if out.write_all(&chunk[..n]).is_err() {
                    return;
                }
                left -= n as u64;
            }
        } else if out.write_all(b"ok").is_err() {
            return;
        }
    }
}

/// A WebSocket server that sends every text message straight back.
fn serve_ws() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut ws = tungstenite::accept(s).unwrap();
                while let Ok(msg) = ws.read() {
                    if msg.is_text() && ws.send(msg).is_err() {
                        return;
                    }
                }
            });
        }
    });
    port
}

const PROTO: &str =
    "syntax = \"proto3\";\npackage t;\nmessage M { string a = 1; }\nservice Echo { rpc Say(M) returns (M); }\n";

#[derive(Clone)]
struct EchoSvc;

impl tonic::server::NamedService for EchoSvc {
    const NAME: &'static str = "t.Echo";
}

impl tonic::codegen::Service<http::Request<tonic::body::Body>> for EchoSvc {
    type Response = http::Response<tonic::body::Body>;
    type Error = std::convert::Infallible;
    type Future = std::pin::Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: http::Request<tonic::body::Body>) -> Self::Future {
        struct Echo;
        impl tonic::server::UnaryService<Vec<u8>> for Echo {
            type Response = Vec<u8>;
            type Future = std::future::Ready<Result<tonic::Response<Vec<u8>>, tonic::Status>>;
            fn call(&mut self, r: tonic::Request<Vec<u8>>) -> Self::Future {
                std::future::ready(Ok(tonic::Response::new(r.into_inner())))
            }
        }
        Box::pin(async move {
            let mut grpc = tonic::server::Grpc::new(insomnia_rs::grpc::codec::RawCodec);
            Ok(grpc.unary(Echo, req).await)
        })
    }
}

/// A gRPC server with one unary method that echoes its message.
fn serve_grpc() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::from_std(l).unwrap();
            let _ = tonic::transport::Server::builder()
                .add_service(EchoSvc)
                .serve_with_incoming(tonic::transport::server::TcpIncoming::from(l).with_nodelay(Some(true)))
                .await;
        });
    });
    std::thread::sleep(Duration::from_millis(200));
    port
}

/// An Insomnia v4 export with `n` requests in folders of 100, the same shape for every run.
fn insomnia_export(n: usize) -> String {
    let mut resources = vec![json!({"_id": "wrk_1", "_type": "workspace", "name": "Bench", "parentId": null})];
    for f in 0..n.div_ceil(100) {
        resources.push(json!({"_id": format!("fld_{f}"), "_type": "request_group", "name": format!("Folder {f}"), "parentId": "wrk_1"}));
    }
    for i in 0..n {
        resources.push(json!({
            "_id": format!("req_{i}"),
            "_type": "request",
            "parentId": format!("fld_{}", i / 100),
            "name": format!("Request {i}"),
            "method": if i % 3 == 0 { "POST" } else { "GET" },
            "url": format!("{{{{ _.base }}}}/items/{i}?page={}", i % 7),
            "headers": [{"name": "Accept", "value": "application/json"}, {"name": "X-Index", "value": i.to_string()}],
            "body": if i % 3 == 0 { json!({"mimeType": "application/json", "text": format!("{{\"id\": {i}}}")}) } else { json!({}) },
        }));
    }
    json!({"_type": "export", "__export_format": 4, "resources": resources}).to_string()
}

/// Write a `data.json` holding one collection of `n` requests, for the window benchmarks.
fn make_data(n: usize, path: &std::path::Path) {
    let ws = insomnia_rs::io::import_any(&insomnia_export(n)).unwrap();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    let data = model::Data {
        workspaces: ws,
        ..Default::default()
    };
    data.save_with(path, &model::secrets::Memory::default());
    let mut f = std::fs::File::open(path).unwrap();
    let mut s = String::new();
    f.read_to_string(&mut s).unwrap();
    assert!(s.len() > n * 50);
}
