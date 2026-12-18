//! Importer and exporter tests across formats.

use super::*;

#[cfg(test)]
pub(crate) mod import_tests {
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
}

#[cfg(test)]
pub(crate) mod malformed_input_tests {
    use crate::io::{import, import_any, import_har, import_openapi, import_postman};

    #[test]
    fn empty_and_garbage_input_is_an_error_not_a_panic() {
        assert!(import("").is_err());
        assert!(import("   ").is_err());
        assert!(import("{not json").is_err());
        assert!(import_any("").is_err());
        assert!(import_any("<<<>>>").is_err());
    }

    #[test]
    fn unknown_json_shapes_are_rejected() {
        let v = serde_json::json!({"hello": "world"});
        assert!(import_postman(&v).is_err());
        assert!(import_har(&v).is_err());
        assert!(import_openapi(&v).is_err());
        assert!(import(&v.to_string()).is_err());
    }

    #[test]
    fn empty_collections_import_without_requests() {
        let postman = serde_json::json!({"info": {"name": "empty"}, "item": []});
        let ws = import_postman(&postman).expect("postman import");
        assert_eq!(ws.len(), 1);
        assert!(ws[0].items.is_empty());

        let har = serde_json::json!({"log": {"entries": []}});
        let ws = import_har(&har).expect("har import");
        assert!(ws.iter().all(|w| w.items.iter().all(|i| i.req().is_none())));
    }

    #[test]
    fn openapi_without_paths_produces_no_requests() {
        let v = serde_json::json!({"openapi": "3.0.0", "info": {"title": "t"}, "paths": {}});
        let ws = import_openapi(&v).expect("openapi import");
        assert!(ws.iter().all(|w| w.items.iter().all(|i| i.req().is_none())));
    }

    #[test]
    fn a_wrong_type_inside_a_known_shape_does_not_panic() {
        // `item` should be an array; a string must be ignored rather than crash the importer.
        let v = serde_json::json!({"info": {"name": "x"}, "item": "oops"});
        let _ = import_postman(&v);
        let har = serde_json::json!({"log": {"entries": [42, null, "x"]}});
        let _ = import_har(&har);
    }
}

#[cfg(test)]
pub(crate) mod export_coverage_tests {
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
        });
        w.environments.push(Environment {
            id: new_id("env"),
            name: "Broken".into(),
            data: "not json".into(),
            color: 0,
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
}

#[cfg(test)]
pub(crate) mod importer_breadth_tests {
    use super::*;

    fn requests(ws: &[Workspace]) -> Vec<RequestData> {
        ws.iter()
            .flat_map(|w| w.items.iter().filter_map(|i| i.req().cloned()))
            .collect()
    }

    #[test]
    fn postman_covers_every_body_auth_and_url_shape() {
        let t = r#"{"info":{"name":"Shop","schema":"x","description":"d"},
          "auth":{"type":"apikey","apikey":[{"key":"key","value":"K"},{"key":"value","value":"V"},{"key":"in","value":"query"}]},
          "item":[
            {"name":"Auth folder","auth":{"type":"basic","basic":[{"key":"username","value":"u"},{"key":"password","value":"p"}]},
             "item":[
               {"name":"form","request":{"method":"POST","url":"https://a.io/form",
                 "body":{"mode":"urlencoded","urlencoded":[{"key":"k","value":"v"},{"key":"off","value":"x","disabled":true}]}}},
               {"name":"multi","request":{"method":"PUT","url":{"raw":"https://a.io/m"},
                 "body":{"mode":"formdata","formdata":[{"key":"f","type":"file","src":"/tmp/x.bin"},{"key":"t","value":"{{v}}"},{"key":"d","value":"1","disabled":true}]}}},
               {"name":"gql","request":{"method":"POST","url":"https://a.io/g",
                 "body":{"mode":"graphql","graphql":{"query":"{ a }","variables":"{\"id\":1}"}}}},
               {"name":"xml","request":{"method":"POST","url":"https://a.io/x",
                 "body":{"mode":"raw","raw":"<a/>","options":{"raw":{"language":"xml"}}}}},
               {"name":"text","request":{"method":"POST","url":"https://a.io/t",
                 "body":{"mode":"raw","raw":"hello","options":{"raw":{"language":"text"}}}}},
               {"name":"sniffed","request":{"method":"POST","url":"https://a.io/s",
                 "body":{"mode":"raw","raw":"[1,2]"}}},
               {"name":"plain","request":{"method":"POST","url":"https://a.io/p",
                 "body":{"mode":"raw","raw":"words"}}},
               {"name":"nobody","request":{"method":"GET","url":"https://a.io/n","body":{"mode":"file"}}},
               {"name":"described","request":{"method":"GET","description":{"content":"from object"},"url":"https://a.io/d"}}
             ]},
            {"name":"Bearer","request":{"method":"GET","url":"https://a.io/b",
              "auth":{"type":"bearer","bearer":[{"key":"token","value":"T"}]},
              "header":[{"key":"X-Off","value":"1","disabled":true},{"key":"Accept","value":"*/*"}]}},
            {"name":"Key header","request":{"method":"GET","url":"https://a.io/k",
              "auth":{"type":"apikey","apikey":[{"key":"key","value":"X-Key"},{"key":"value","value":"v"},{"key":"in","value":"header"}]}}},
            {"name":"Unknown auth","request":{"method":"GET","url":"https://a.io/u","auth":{"type":"oauth2"}}},
            {"name":"Documented","request":{"method":"GET","url":"https://a.io/doc","description":"item text"}}
          ]}"#;
        let ws = import_any(t).unwrap();
        let rs = requests(&ws);
        assert!(rs.len() >= 12, "{}", rs.len());
        assert!(
            rs.iter()
                .any(|r| r.body_kind == BodyKind::FormUrlEncoded && r.body_form.len() == 2)
        );
        assert!(
            rs.iter()
                .any(|r| r.body_kind == BodyKind::Multipart && r.body_form.iter().any(|p| p.value.starts_with('@')))
        );
        assert!(rs.iter().any(|r| r.body_kind == BodyKind::Graphql));
        assert!(rs.iter().any(|r| r.body_kind == BodyKind::Xml));
        assert!(
            rs.iter()
                .any(|r| r.body_kind == BodyKind::Json && r.body_text == "[1,2]")
        );
        assert!(rs.iter().any(|r| r.body_kind == BodyKind::Text));
        assert!(rs.iter().any(|r| r.auth.kind == AuthKind::Basic));
        assert!(rs.iter().any(|r| r.auth.kind == AuthKind::Bearer));
        assert!(
            rs.iter()
                .any(|r| r.auth.kind == AuthKind::ApiKey && r.auth.c == "query")
        );
        assert!(
            rs.iter()
                .any(|r| r.auth.kind == AuthKind::ApiKey && r.auth.c == "header")
        );
        assert!(rs.iter().any(|r| r.description == "from object"));
        assert!(rs.iter().any(|r| r.description == "item text"));
    }

    #[test]
    fn postman_collection_variables_and_legacy_auth_arrays_are_read() {
        let t = r#"{"info":{"name":"Legacy","schema":"https://schema.getpostman.com/json/collection/v2.0.0/collection.json"},
          "variable":[{"key":"base","value":"x.io"}],
          "item":[{"name":"r","request":{"method":"GET","url":"https://{{base}}/a",
            "auth":{"type":"basic","basic":{"username":"u","password":"p"}}}}]}"#;
        let ws = import_any(t).unwrap();
        assert!(ws[0].base_env.contains("x.io"));
        assert!(requests(&ws).iter().any(|r| r.auth.kind == AuthKind::Basic));
    }

    #[test]
    fn har_reads_form_multipart_text_and_json_bodies() {
        let t = r#"{"log":{"entries":[
          {"request":{"method":"POST","url":"https://h.io/form","headers":[{"name":"Accept","value":"x"},{"name":":authority","value":"h"}],
            "postData":{"mimeType":"application/x-www-form-urlencoded","params":[{"name":"a","value":"1"}]}}},
          {"request":{"method":"POST","url":"https://h.io/multi","headers":[],
            "postData":{"mimeType":"multipart/form-data","params":[{"name":"f","value":"v"}]}}},
          {"request":{"method":"POST","url":"https://h.io/text","headers":[],
            "postData":{"mimeType":"text/plain","text":"hi"}}},
          {"request":{"method":"PUT","url":"https://h.io/json","headers":[],
            "postData":{"mimeType":"application/json","text":"{\"a\":1}"}}},
          {"request":{"method":"GET","url":"not a url","headers":[]}}
        ]}}"#;
        let ws = import_any(t).unwrap();
        let rs = requests(&ws);
        assert_eq!(rs.len(), 5);
        assert!(
            rs.iter()
                .any(|r| r.body_kind == BodyKind::FormUrlEncoded && r.body_form[0].name == "a")
        );
        assert!(rs.iter().any(|r| r.body_kind == BodyKind::Multipart));
        assert!(rs.iter().any(|r| r.body_kind == BodyKind::Text && r.body_text == "hi"));
        assert!(
            rs.iter()
                .any(|r| r.body_kind == BodyKind::Json && r.body_text.contains("\"a\""))
        );
    }

    #[test]
    fn openapi_resolves_refs_composition_and_formats() {
        let t = r##"{"openapi":"3.0.3","info":{"title":"Shop","description":"all of it"},
          "servers":[{"url":"https://s.io/api/"}],
          "paths":{
            "/pets/{id}":{
              "parameters":[{"$ref":"#/components/parameters/Id"},{"name":"X-Trace","in":"header","example":"t1","required":true}],
              "get":{"operationId":"get","description":"Fetch one","tags":["pets"],
                "parameters":[{"name":"q","in":"query","schema":{"type":"string","default":"d"},"description":"search"},
                              {"name":"n","in":"query","schema":{"type":"integer","example":7}},
                              {"name":"h","in":"header","schema":{"type":"string"}},
                              {"name":"cookie","in":"cookie"}]}
            },
            "/pets":{
              "post":{"summary":"Create","tags":["pets"],
                "requestBody":{"content":{"application/json":{"schema":{"$ref":"#/components/schemas/Pet"}}}}},
              "put":{"description":"Replace","tags":["pets"],
                "requestBody":{"content":{"application/json":{"example":{"name":"fixed"}}}}},
              "delete":{"summary":"Remove","requestBody":{"content":{"text/plain":{"schema":{"type":"string"}}}}},
              "patch":{"tags":["pets"],"requestBody":{"content":{"application/xml":{"schema":{"type":"object"}}}}},
              "head":{},
              "options":{},
              "trace":{}
            },
            "/forms":{
              "post":{"requestBody":{"content":{"application/x-www-form-urlencoded":{"schema":{"type":"object","properties":{"a":{"type":"string"},"b":{"type":"integer","example":2}}}}}}},
              "put":{"requestBody":{"content":{"multipart/form-data":{"schema":{"type":"object","properties":{"f":{"type":"string","format":"binary"}}}}}}}
            },
            "/items":{"get":{"responses":{"200":{}}}},
            "/broken": "not an object"
          },
          "components":{
            "parameters":{"Id":{"name":"id","in":"path","example":"42"}},
            "schemas":{
              "Pet":{"type":"object","properties":{
                "name":{"type":"string","example":"rex"},
                "kind":{"type":"string","enum":["dog","cat"]},
                "age":{"type":"integer","default":3},
                "tags":{"type":"array","items":{"type":"string"}},
                "ok":{"type":"boolean"},
                "when":{"type":"string","format":"date-time"},
                "day":{"type":"string","format":"date"},
                "id":{"type":"string","format":"uuid"},
                "blob":{"type":"string","format":"binary"},
                "extra":{"allOf":[{"type":"object","properties":{"x":{"type":"integer"}}}]},
                "either":{"oneOf":[{"type":"number"}]},
                "nothing":{},
                "ref":{"$ref":"#/components/schemas/Tag"},
                "num":{"type":"number"}
              }},
              "Tag":{"type":"string","example":"t"}
            }
          }}"##;
        let ws = import_any(t).unwrap();
        let w = &ws[0];
        assert_eq!(w.name, "Shop");
        assert!(w.base_env.contains("https://s.io/api"));
        let rs = requests(&ws);
        let fetch = rs
            .iter()
            .find(|r| r.method == "GET" && r.url.ends_with("/pets/:id"))
            .unwrap();
        assert_eq!(fetch.path_params[0].value, "42");
        assert!(fetch.headers.iter().any(|h| h.name == "X-Trace" && h.enabled));
        assert!(fetch.params.iter().any(|p| p.name == "q" && p.value == "d"));
        assert!(fetch.params.iter().any(|p| p.name == "n" && p.value == "7"));
        assert!(fetch.headers.iter().any(|h| h.name == "h"));
        assert_eq!(fetch.description, "Fetch one");
        let post = rs
            .iter()
            .find(|r| r.method == "POST" && r.url.ends_with("/pets"))
            .unwrap();
        assert_eq!(post.body_kind, BodyKind::Json);
        assert!(post.body_text.contains("\"name\": \"rex\""));
        assert!(post.body_text.contains("\"kind\": \"dog\""));
        assert!(post.body_text.contains("\"age\": 3"));
        assert!(post.body_text.contains("2020-01-01T00:00:00Z"));
        assert!(post.body_text.contains("\"day\""));
        assert!(post.body_text.contains("00000000-0000-0000-0000-000000000000"));
        assert!(post.body_text.contains("\"ok\": true"));
        assert!(post.body_text.contains("\"x\": 0"));
        let put = rs
            .iter()
            .find(|r| r.method == "PUT" && r.url.ends_with("/pets"))
            .unwrap();
        assert!(put.body_text.contains("fixed"));
        assert!(rs.iter().any(|r| r.method == "DELETE" && r.description == "Remove"));
        assert!(rs.iter().any(|r| r.method == "PATCH"));
        let form = rs
            .iter()
            .find(|r| r.method == "POST" && r.url.ends_with("/forms"))
            .unwrap();
        assert_eq!(form.body_kind, BodyKind::FormUrlEncoded);
        assert!(form.body_form.iter().any(|p| p.name == "b" && p.value == "2"));
        let multi = rs
            .iter()
            .find(|r| r.method == "PUT" && r.url.ends_with("/forms"))
            .unwrap();
        assert_eq!(multi.body_kind, BodyKind::Multipart);
        assert!(w.items.iter().any(|i| i.is_folder() && i.name == "pets"));
    }

    #[test]
    fn swagger_two_uses_host_base_path_and_scheme() {
        let t = r#"{"swagger":"2.0","info":{"title":"Old"},"host":"old.io","basePath":"/v2","schemes":["http"],
          "paths":{"/things/{id}":{"get":{"parameters":[{"name":"id","in":"path","required":true,"type":"string"}]}}}}"#;
        let ws = import_any(t).unwrap();
        assert!(ws[0].base_env.contains("http://old.io/v2"));
        let r = requests(&ws).remove(0);
        assert!(r.url.ends_with("/things/:id"));
    }

    #[test]
    fn a_spec_without_servers_or_a_title_gets_defaults() {
        let t = r#"{"openapi":"3.0.0","info":{},"paths":{"/x":{"get":{}}}}"#;
        let ws = import_any(t).unwrap();
        assert_eq!(ws[0].name, "OpenAPI Import");
        assert!(ws[0].base_env.contains("http://localhost"));
    }
}
