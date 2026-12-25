use super::*;

fn request(kind: ItemKind) -> Item {
    Item {
        id: new_id("req"),
        parent: None,
        name: "R".into(),
        expanded: false,
        kind,
    }
}

/// Every body and auth variant, both protocols, folders, environments and disabled pairs must survive
/// an export followed by an import.
#[test]
fn every_body_auth_and_protocol_round_trips() {
    let mut w = Workspace::new("All");
    w.base_env = r#"{"host":"h"}"#.into();
    w.environments.push(Environment {
        id: new_id("env"),
        name: "Dev".into(),
        data: r#"{"host":"dev"}"#.into(),
        color: 0,
        private: false,
        parent: None,
    });
    w.environments.push(Environment {
        id: new_id("env"),
        name: "Broken".into(),
        data: "not json".into(),
        color: 0,
        private: false,
        parent: None,
    });
    let folder = new_id("fld");
    w.items.push(Item {
        id: folder.clone(),
        parent: None,
        name: "F".into(),
        expanded: true,
        kind: ItemKind::Folder,
    });

    let bodies = [
        BodyKind::None,
        BodyKind::Json,
        BodyKind::FormUrlEncoded,
        BodyKind::Multipart,
        BodyKind::Graphql,
        BodyKind::Xml,
        BodyKind::Yaml,
        BodyKind::Text,
    ];
    let auths = [
        AuthKind::None,
        AuthKind::Basic,
        AuthKind::Bearer,
        AuthKind::ApiKey,
        AuthKind::Digest,
        AuthKind::OAuth2,
    ];
    for (i, body) in bodies.iter().enumerate() {
        let mut r = RequestData::default();
        r.url = format!("https://x.test/{i}");
        r.body_kind = *body;
        r.body_text = "{\"q\": 1}".into();
        r.body_form = vec![Pair::new("k", "v")];
        r.body_vars = if i % 2 == 0 {
            r#"{"id": 3}"#.into()
        } else {
            "not json".into()
        };
        r.follow_redirects = i % 2 == 0;
        let mut disabled = Pair::new("off", "1");
        disabled.enabled = false;
        disabled.description = "note".into();
        r.params = vec![disabled];
        r.headers = vec![Pair::new("H", "v")];
        r.path_params = vec![Pair::new("p", "1")];
        r.pre_script = "pre".into();
        r.post_script = "post".into();
        w.items.push(Item {
            parent: Some(folder.clone()),
            ..request(ItemKind::Request(Box::new(r)))
        });
    }
    for (i, kind) in auths.iter().enumerate() {
        let mut r = RequestData::default();
        r.url = format!("https://a.test/{i}");
        r.auth = Auth {
            kind: *kind,
            a: "a".into(),
            b: "b".into(),
            c: if i == 3 { "query".into() } else { "Bearer".into() },
            d: "scope".into(),
            e: "user".into(),
            f: "pw".into(),
            g: "https://tok".into(),
            disabled: i == 1,
        };
        w.items.push(request(ItemKind::Request(Box::new(r))));
    }
    let mut ws = RequestData::default();
    ws.proto = ReqProto::Ws;
    ws.url = "wss://w.test".into();
    ws.body_text = "hello".into();
    ws.headers = vec![Pair::new("Sec", "1")];
    w.items.push(request(ItemKind::Request(Box::new(ws))));
    let mut grpc = RequestData::default();
    grpc.proto = ReqProto::Grpc;
    grpc.url = "grpc://g.test".into();
    grpc.grpc_proto = "svc.proto".into();
    grpc.grpc_method = "pkg.Svc/Call".into();
    w.items.push(request(ItemKind::Request(Box::new(grpc))));

    let out = export_workspace(&w);
    assert!(out.contains("\"__export_format\": 4"));
    let back = import(&out).expect("own export must import");
    assert_eq!(back.len(), 1);
    let items = &back[0].items;
    // 1 folder + 8 body requests + 6 auth requests + ws + grpc
    assert_eq!(items.len(), 17);
    assert_eq!(
        back[0].environments.len(),
        2,
        "an environment with invalid JSON is still exported, as {{}}"
    );
    assert!(back[0].base_env.contains("\"host\""));
    assert!(
        items
            .iter()
            .any(|i| i.name == "R" && i.req().is_some_and(|r| r.proto == ReqProto::Ws))
    );
    assert!(items.iter().any(|i| i.req().is_some_and(|r| r.proto == ReqProto::Grpc)));
}

#[test]
fn request_order_survives_an_export_and_import() {
    let mut w = Workspace::new("order");
    for name in ["third", "first", "second"] {
        w.items.push(Item {
            id: new_id("req"),
            parent: None,
            name: name.into(),
            expanded: true,
            kind: ItemKind::Request(Box::default()),
        });
    }
    let back = import(&export_workspace(&w)).expect("import");
    let names: Vec<&str> = back[0].items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, vec!["third", "first", "second"]);
}

#[test]
fn a_request_proxy_survives_export_and_import() {
    for proxy in [None, Some(String::new()), Some("http://proxy.local:3128".to_string())] {
        let mut w = Workspace::new("P");
        let mut r = RequestData::default();
        r.proxy = proxy.clone();
        w.items.push(Item {
            id: "req_1".into(),
            parent: None,
            name: "R".into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
        let text = export_workspace(&w);
        assert_eq!(text.contains("settingProxy"), proxy.is_some());
        let back = import_any(&text).unwrap();
        assert_eq!(back[0].items[0].req().unwrap().proxy, proxy);
    }
}

#[test]
fn grpc_import_folders_and_reflection_survive_export_and_import() {
    let mut w = Workspace::new("G");
    let mut r = RequestData::default();
    r.proto = ReqProto::Grpc;
    r.grpc_proto = "a.proto; b.proto".into();
    r.grpc_includes = "/protos".into();
    r.grpc_reflect = true;
    w.items.push(Item {
        id: "req_g".into(),
        parent: None,
        name: "G".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(r)),
    });
    let back = import_any(&export_workspace(&w)).unwrap();
    let g = back[0].items[0].req().unwrap();
    assert_eq!(
        (g.grpc_proto.as_str(), g.grpc_includes.as_str(), g.grpc_reflect),
        ("a.proto; b.proto", "/protos", true)
    );
}

#[test]
fn client_certificates_survive_export_and_import_without_their_passphrase() {
    let mut w = Workspace::new("Certs");
    w.client_certs = vec![
        ClientCert {
            id: "crt_pem".into(),
            host: "api.test".into(),
            cert: "/c.pem".into(),
            key: "/k.pem".into(),
            passphrase: "secret".into(),
            enabled: true,
        },
        ClientCert {
            id: "crt_p12".into(),
            host: "*.corp".into(),
            cert: "/b.pfx".into(),
            key: String::new(),
            passphrase: "secret".into(),
            enabled: false,
        },
    ];
    let text = export_workspace(&w);
    assert!(!text.contains("secret"), "the passphrase is not exported");
    let back = &import_any(&text).unwrap()[0].client_certs;
    assert_eq!(back.len(), 2);
    assert_eq!(
        (back[0].cert.as_str(), back[0].key.as_str(), back[0].enabled),
        ("/c.pem", "/k.pem", true)
    );
    assert_eq!(
        (back[1].cert.as_str(), back[1].key.as_str(), back[1].enabled),
        ("/b.pfx", "", false)
    );
    assert!(back.iter().all(|c| c.passphrase.is_empty()));
}

#[test]
fn a_mock_server_and_its_routes_survive_export_and_import() {
    let mut w = Workspace::new_mock("Mocks");
    w.mock_routes.push(MockRoute {
        id: "mock_1".into(),
        method: "POST".into(),
        path: "/charges".into(),
        status: 201,
        body: "{\"ok\": true}".into(),
        content_type: "application/json".into(),
        enabled: false,
    });
    let text = export_workspace(&w);
    assert!(text.contains("\"mock-server\""));
    let back = import_any(&text).unwrap().remove(0);
    assert!(back.is_mock());
    let r = &back.mock_routes[0];
    assert_eq!(
        (r.method.as_str(), r.path.as_str(), r.status, r.enabled),
        ("POST", "/charges", 201, false)
    );
    assert_eq!(r.content_type, "application/json");

    // Insomnia's own files may leave out the method and the leading slash.
    let insomnia = r#"{"_type":"export","__export_format":4,"resources":[
        {"_id":"wrk_m","_type":"workspace","name":"M","scope":"mock-server"},
        {"_id":"mr_1","_type":"mock_route","parentId":"wrk_m","name":"users","body":"[]"}]}"#;
    let back = import_any(insomnia).unwrap().remove(0);
    assert!(back.is_mock());
    assert_eq!(
        (back.mock_routes[0].method.as_str(), back.mock_routes[0].path.as_str()),
        ("GET", "/users")
    );
    assert_eq!(back.mock_routes[0].status, 200);
}
