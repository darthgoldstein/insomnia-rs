use super::*;

#[test]
fn postman() {
    let t = r#"{"info":{"name":"P","schema":"https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
      "variable":[{"key":"host","value":"x.io"}],
      "item":[{"name":"F","item":[{"name":"r","request":{"method":"POST","header":[{"key":"A","value":"b"}],
      "url":{"raw":"https://{{host}}/a?q=1","query":[{"key":"q","value":"1"}]},
      "body":{"mode":"raw","raw":"{\"a\":1}","options":{"raw":{"language":"json"}}},
      "auth":{"type":"bearer","bearer":[{"key":"token","value":"{{tok}}"}]}}}]}]}"#;
    let ws = import_any(t).unwrap();
    assert_eq!(ws[0].items.len(), 2);
    let r = ws[0].items[1].req().unwrap();
    assert_eq!(r.method, "POST");
    assert_eq!(r.url, "https://{{ _.host }}/a");
    assert_eq!(r.body_kind, BodyKind::Json);
    assert_eq!(r.auth.b, "{{ _.tok }}");
    assert!(ws[0].base_env.contains("x.io"));
}

#[test]
fn har() {
    let t = r#"{"log":{"entries":[{"request":{"method":"GET","url":"https://a.b/c?d=e","headers":[],"queryString":[{"name":"d","value":"e"}]}}]}}"#;
    let ws = import_any(t).unwrap();
    let r = ws[0].items[0].req().unwrap();
    assert_eq!(r.url, "https://a.b/c");
    assert_eq!(r.params[0].name, "d");
    assert_eq!(ws[0].items[0].name, "GET /c?d=e".split('?').next().unwrap().to_string());
}

#[test]
fn openapi_yaml() {
    let t = "openapi: 3.0.0\ninfo:\n  title: Pets\nservers:\n  - url: https://p.io/v1\npaths:\n  /pets/{id}:\n    get:\n      summary: Get pet\n      tags: [pets]\n      parameters:\n        - name: id\n          in: path\n          required: true\n        - name: verbose\n          in: query\n  /pets:\n    post:\n      requestBody:\n        content:\n          application/json:\n            schema:\n              type: object\n              properties:\n                name: {type: string}\n                age: {type: integer}\n";
    let ws = import_any(t).unwrap();
    let w = &ws[0];
    assert_eq!(w.name, "Pets");
    assert!(w.base_env.contains("https://p.io/v1"));
    let get = w.items.iter().find(|i| i.name == "Get pet").unwrap().req().unwrap();
    assert_eq!(get.url, "{{ _.base_url }}/pets/:id");
    assert_eq!(get.params[0].name, "verbose");
    let post = w
        .items
        .iter()
        .find(|i| i.req().map(|r| r.method == "POST").unwrap_or(false))
        .unwrap()
        .req()
        .unwrap();
    assert!(post.body_text.contains("\"name\": \"string\""));
    assert!(w.items.iter().any(|i| i.is_folder() && i.name == "pets"));
}

#[test]
fn ws_and_grpc_roundtrip() {
    let mut w = Workspace::new("T");
    let ws = RequestData {
        proto: ReqProto::Ws,
        url: "wss://x.test/s".into(),
        body_text: "ping".into(),
        headers: vec![Pair::new("X-A", "1")],
        ..Default::default()
    };
    let gr = RequestData {
        proto: ReqProto::Grpc,
        url: "localhost:50051".into(),
        body_text: "{\"name\":\"a\"}".into(),
        grpc_proto: "/p/hello.proto".into(),
        grpc_method: "/h.Greeter/SayHello".into(),
        headers: vec![Pair::new("authorization", "t")],
        ..Default::default()
    };
    w.items.push(Item {
        id: "w1".into(),
        parent: None,
        name: "sock".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(ws)),
    });
    w.items.push(Item {
        id: "g1".into(),
        parent: None,
        name: "rpc".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(gr)),
    });
    let back = import(&export_workspace(&w)).unwrap();
    let rs: Vec<_> = back[0].items.iter().filter_map(|i| i.req()).collect();
    assert_eq!(rs.len(), 2);
    let a = rs.iter().find(|r| r.proto == ReqProto::Ws).unwrap();
    assert_eq!(
        (a.url.as_str(), a.body_text.as_str(), a.headers[0].name.as_str()),
        ("wss://x.test/s", "ping", "X-A")
    );
    let b = rs.iter().find(|r| r.proto == ReqProto::Grpc).unwrap();
    assert_eq!(
        (
            b.grpc_proto.as_str(),
            b.grpc_method.as_str(),
            b.headers[0].value.as_str()
        ),
        ("/p/hello.proto", "/h.Greeter/SayHello", "t")
    );
}
