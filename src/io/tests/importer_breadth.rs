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
