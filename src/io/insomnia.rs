#![allow(clippy::field_reassign_with_default)]
//! Insomnia v4 exports: writing a workspace and reading one back.

use super::*;

pub fn export_workspace(w: &Workspace) -> String {
    let mut res: Vec<Value> = vec![];
    res.push(json!({"_id": w.id, "_type": "workspace", "parentId": null, "name": w.name, "description": w.description, "scope": "collection"}));
    let base_id = format!("env_base_{}", w.id);
    res.push(json!({
        "_id": base_id, "_type": "environment", "parentId": w.id, "name": "Base Environment",
        "data": serde_json::from_str::<Value>(&w.base_env).unwrap_or(json!({})),
    }));
    for e in &w.environments {
        res.push(json!({
            "_id": e.id, "_type": "environment", "parentId": base_id, "name": e.name,
            "data": serde_json::from_str::<Value>(&e.data).unwrap_or(json!({})),
        }));
    }
    for it in &w.items {
        let parent = it.parent.clone().unwrap_or_else(|| w.id.clone());
        match &it.kind {
            ItemKind::Folder => {
                res.push(json!({"_id": it.id, "_type": "request_group", "parentId": parent, "name": it.name}))
            }
            ItemKind::Request(r) => {
                let plist = |v: &Vec<Pair>| -> Vec<Value> {
                    v.iter().map(|p| json!({"name": p.name, "value": p.value, "description": p.description, "disabled": !p.enabled})).collect()
                };
                let body = match r.body_kind {
                    BodyKind::None => json!({}),
                    BodyKind::FormUrlEncoded => {
                        json!({"mimeType": "application/x-www-form-urlencoded", "params": plist(&r.body_form)})
                    }
                    BodyKind::Multipart => json!({"mimeType": "multipart/form-data", "params": plist(&r.body_form)}),
                    BodyKind::Graphql => {
                        let vars = serde_json::from_str::<Value>(&r.body_vars).unwrap_or(Value::Null);
                        let mut o = serde_json::Map::new();
                        o.insert("query".into(), json!(r.body_text));
                        if !vars.is_null() {
                            o.insert("variables".into(), vars);
                        }
                        json!({"mimeType": "application/graphql", "text": Value::Object(o).to_string()})
                    }
                    k => json!({"mimeType": k.content_type().unwrap_or("text/plain"), "text": r.body_text}),
                };
                let auth = match r.auth.kind {
                    AuthKind::None => json!({}),
                    AuthKind::OAuth2 => {
                        json!({"type": "oauth2", "grantType": r.auth.g, "accessTokenUrl": r.auth.a, "clientId": r.auth.b, "clientSecret": r.auth.c, "scope": r.auth.d, "username": r.auth.e, "password": r.auth.f, "disabled": r.auth.disabled})
                    }
                    AuthKind::Digest => {
                        json!({"type": "digest", "username": r.auth.a, "password": r.auth.b, "disabled": r.auth.disabled})
                    }
                    AuthKind::Basic => {
                        json!({"type": "basic", "username": r.auth.a, "password": r.auth.b, "disabled": r.auth.disabled})
                    }
                    AuthKind::Bearer => {
                        json!({"type": "bearer", "token": r.auth.b, "prefix": r.auth.c, "disabled": r.auth.disabled})
                    }
                    AuthKind::ApiKey => {
                        json!({"type": "apikey", "key": r.auth.a, "value": r.auth.b, "addTo": if r.auth.c == "query" {"queryParams"} else {"header"}, "disabled": r.auth.disabled})
                    }
                };
                if r.proto == ReqProto::Ws {
                    res.push(json!({"_id": it.id, "_type": "websocket_request", "parentId": parent, "name": it.name, "url": r.url, "description": r.description, "headers": plist(&r.headers), "message": r.body_text}));
                    continue;
                }
                if r.proto == ReqProto::Grpc {
                    res.push(json!({"_id": it.id, "_type": "grpc_request", "parentId": parent, "name": it.name, "url": r.url, "description": r.description, "metadata": plist(&r.headers), "body": {"text": r.body_text}, "protoFilePath": r.grpc_proto, "protoMethodName": r.grpc_method}));
                    continue;
                }
                res.push(json!({
                    "_id": it.id, "_type": "request", "parentId": parent, "name": it.name,
                    "method": r.method, "url": r.url, "description": r.description, "preRequestScript": r.pre_script, "afterResponseScript": r.post_script,
                    "parameters": plist(&r.params), "pathParameters": plist(&r.path_params), "headers": plist(&r.headers),
                    "body": body, "authentication": auth,
                    "settingFollowRedirects": if r.follow_redirects { "global" } else { "off" },
                }));
            }
        }
    }
    serde_json::to_string_pretty(&json!({
        "_type": "export",
        "__export_format": 4,
        "__export_date": iso8601(now_secs()),
        "__export_source": "insomnia-rs",
        "resources": res,
    }))
    .unwrap_or_default()
}

/// Import an Insomnia v4 export (or a bare curl command). Returns new workspaces.
pub fn import(text: &str) -> Result<Vec<Workspace>, String> {
    let text = text.trim();
    if text.starts_with("curl") {
        let r = crate::http::from_curl(text).ok_or("Could not parse curl command")?;
        let mut w = Workspace::new("Imported from curl");
        let name = if r.url.is_empty() {
            "curl request".to_string()
        } else {
            r.url.clone()
        };
        w.items.push(Item {
            id: new_id("req"),
            parent: None,
            name,
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
        return Ok(vec![w]);
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("Not valid JSON: {e}"))?;
    let resources = v
        .get("resources")
        .and_then(|r| r.as_array())
        .ok_or("No `resources` array found; is this an Insomnia export?")?;

    let mut workspaces: Vec<Workspace> = vec![];
    for r in resources.iter().filter(|r| s(r, "_type") == "workspace") {
        let mut w = Workspace::new(&s(r, "name"));
        w.id = s(r, "_id");
        w.description = s(r, "description");
        workspaces.push(w);
    }
    if workspaces.is_empty() {
        return Err("Export contains no workspace".into());
    }

    let ws_ids: Vec<String> = workspaces.iter().map(|w| w.id.clone()).collect();
    let root_of = |mut pid: String| -> Option<usize> {
        for _ in 0..64 {
            if let Some(i) = ws_ids.iter().position(|w| *w == pid) {
                return Some(i);
            }
            let next = resources
                .iter()
                .find(|r| s(r, "_id") == pid)
                .map(|r| s(r, "parentId"))?;
            pid = next;
        }
        None
    };

    for r in resources {
        let ty = s(r, "_type");
        let pid = s(r, "parentId");
        let Some(wi) = root_of(pid.clone()) else { continue };
        let is_ws_parent = workspaces[wi].id == pid;
        let parent = if is_ws_parent { None } else { Some(pid.clone()) };
        match ty.as_str() {
            "request_group" => workspaces[wi].items.push(Item {
                id: s(r, "_id"),
                parent,
                name: s(r, "name"),
                expanded: true,
                kind: ItemKind::Folder,
            }),
            "websocket_request" | "grpc_request" => {
                let mut rd = RequestData::default();
                rd.url = s(r, "url");
                rd.description = s(r, "description");
                if ty == "websocket_request" {
                    rd.proto = ReqProto::Ws;
                    rd.headers = pairs(r, "headers");
                    rd.body_text = s(r, "message");
                } else {
                    rd.proto = ReqProto::Grpc;
                    rd.headers = pairs(r, "metadata");
                    rd.body_text = r.get("body").map(|b| s(b, "text")).unwrap_or_default();
                    rd.grpc_proto = s(r, "protoFilePath");
                    rd.grpc_method = s(r, "protoMethodName");
                }
                workspaces[wi].items.push(Item {
                    id: s(r, "_id"),
                    parent,
                    name: s(r, "name"),
                    expanded: true,
                    kind: ItemKind::Request(Box::new(rd)),
                });
            }
            "request" => {
                let mut rd = RequestData::default();
                rd.method = if s(r, "method").is_empty() {
                    "GET".into()
                } else {
                    s(r, "method")
                };
                rd.url = s(r, "url");
                rd.description = s(r, "description");
                rd.pre_script = s(r, "preRequestScript");
                rd.post_script = s(r, "afterResponseScript");
                rd.params = pairs(r, "parameters");
                rd.path_params = pairs(r, "pathParameters");
                rd.headers = pairs(r, "headers");
                rd.follow_redirects = s(r, "settingFollowRedirects") != "off";
                if let Some(b) = r.get("body") {
                    let mime = s(b, "mimeType");
                    let text = s(b, "text");
                    if mime.contains("json") {
                        rd.body_kind = BodyKind::Json;
                        rd.body_text = text;
                    } else if mime.contains("graphql") {
                        rd.body_kind = BodyKind::Graphql;
                        if let Ok(g) = serde_json::from_str::<Value>(&text) {
                            rd.body_text = s(&g, "query");
                            rd.body_vars = g
                                .get("variables")
                                .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
                                .unwrap_or_default();
                        } else {
                            rd.body_text = text;
                        }
                    } else if mime.contains("x-www-form-urlencoded") {
                        rd.body_kind = BodyKind::FormUrlEncoded;
                        rd.body_form = pairs(b, "params");
                    } else if mime.contains("multipart") {
                        rd.body_kind = BodyKind::Multipart;
                        rd.body_form = pairs(b, "params");
                    } else if mime.contains("xml") {
                        rd.body_kind = BodyKind::Xml;
                        rd.body_text = text;
                    } else if mime.contains("yaml") {
                        rd.body_kind = BodyKind::Yaml;
                        rd.body_text = text;
                    } else if !mime.is_empty() || !text.is_empty() {
                        rd.body_kind = BodyKind::Text;
                        rd.body_text = text;
                    }
                }
                if let Some(a) = r.get("authentication") {
                    let off = a.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false);
                    match s(a, "type").as_str() {
                        "basic" => {
                            rd.auth = Auth {
                                kind: AuthKind::Basic,
                                a: s(a, "username"),
                                b: s(a, "password"),
                                c: "Bearer".into(),
                                disabled: off,
                                ..Default::default()
                            }
                        }
                        "oauth2" => {
                            rd.auth = Auth {
                                kind: AuthKind::OAuth2,
                                a: s(a, "accessTokenUrl"),
                                b: s(a, "clientId"),
                                c: s(a, "clientSecret"),
                                d: s(a, "scope"),
                                e: s(a, "username"),
                                f: s(a, "password"),
                                g: if s(a, "grantType").is_empty() {
                                    "client_credentials".into()
                                } else {
                                    s(a, "grantType")
                                },
                                disabled: off,
                            }
                        }
                        "digest" => {
                            rd.auth = Auth {
                                kind: AuthKind::Digest,
                                a: s(a, "username"),
                                b: s(a, "password"),
                                c: "Bearer".into(),
                                disabled: off,
                                ..Default::default()
                            }
                        }
                        "bearer" => {
                            rd.auth = Auth {
                                kind: AuthKind::Bearer,
                                a: String::new(),
                                b: s(a, "token"),
                                c: if s(a, "prefix").is_empty() {
                                    "Bearer".into()
                                } else {
                                    s(a, "prefix")
                                },
                                disabled: off,
                                ..Default::default()
                            }
                        }
                        "apikey" => {
                            rd.auth = Auth {
                                kind: AuthKind::ApiKey,
                                a: s(a, "key"),
                                b: s(a, "value"),
                                c: if s(a, "addTo") == "queryParams" {
                                    "query".into()
                                } else {
                                    "header".into()
                                },
                                disabled: off,
                                ..Default::default()
                            }
                        }
                        _ => {}
                    }
                }
                workspaces[wi].items.push(Item {
                    id: s(r, "_id"),
                    parent,
                    name: s(r, "name"),
                    expanded: true,
                    kind: ItemKind::Request(Box::new(rd)),
                });
            }
            "environment" => {
                let data = r
                    .get("data")
                    .map(|d| serde_json::to_string_pretty(d).unwrap_or_default())
                    .unwrap_or_else(|| "{}".into());
                if is_ws_parent || s(r, "name") == "Base Environment" {
                    workspaces[wi].base_env = data;
                } else {
                    workspaces[wi].environments.push(Environment {
                        id: s(r, "_id"),
                        name: s(r, "name"),
                        data,
                        color: 0x7d69cb,
                    });
                }
            }
            _ => {}
        }
    }
    // Fresh ids avoid collisions with already-imported copies.
    for w in &mut workspaces {
        let mut map = std::collections::HashMap::new();
        for it in &w.items {
            map.insert(it.id.clone(), new_id(if it.is_folder() { "fld" } else { "req" }));
        }
        for it in &mut w.items {
            it.id = map[&it.id].clone();
            if let Some(p) = &it.parent {
                it.parent = map.get(p).cloned();
            }
        }
        w.id = new_id("wrk");
    }
    Ok(workspaces)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn export_import_roundtrip() {
        let mut w = Workspace::new("W");
        let fid = new_id("fld");
        w.items.push(Item {
            id: fid.clone(),
            parent: None,
            name: "F".into(),
            expanded: true,
            kind: ItemKind::Folder,
        });
        let mut r = RequestData::default();
        r.url = "https://a.b".into();
        r.body_kind = BodyKind::Json;
        r.body_text = "{}".into();
        w.items.push(Item {
            id: new_id("req"),
            parent: Some(fid),
            name: "R".into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
        let out = export_workspace(&w);
        let back = import(&out).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].items.len(), 2);
        assert_eq!(back[0].items[1].parent.as_deref(), Some(back[0].items[0].id.as_str()));
        assert_eq!(back[0].items[1].req().unwrap().body_kind, BodyKind::Json);
    }
}

#[cfg(test)]
pub(crate) mod insomnia_breadth_tests {
    use super::*;

    fn export(resources: &str) -> String {
        format!(r#"{{"_type":"export","__export_format":4,"resources":[{resources}]}}"#)
    }

    #[test]
    fn every_insomnia_body_and_auth_shape_is_imported() {
        let text = export(
            r#"{"_id":"wrk_1","_type":"workspace","name":"Main","description":"d"},
            {"_id":"fld_1","_type":"request_group","parentId":"wrk_1","name":"Group"},
            {"_id":"fld_2","_type":"request_group","parentId":"fld_1","name":"Nested"},
            {"_id":"req_json","_type":"request","parentId":"fld_2","name":"json","method":"","url":"https://a.io/j",
              "body":{"mimeType":"application/json","text":"{}"},"parameters":[{"name":"q","value":"1"}],
              "pathParameters":[{"name":"id","value":"3"}],"headers":[{"name":"A","value":"b"}],
              "settingFollowRedirects":"off","preRequestScript":"a","afterResponseScript":"b","description":"x",
              "authentication":{"type":"basic","username":"u","password":"p"}},
            {"_id":"req_gql","_type":"request","parentId":"wrk_1","name":"gql","method":"POST","url":"https://a.io/g",
              "body":{"mimeType":"application/graphql","text":"{\"query\":\"{a}\",\"variables\":{\"x\":1}}"},
              "authentication":{"type":"bearer","token":"t","prefix":"Token"}},
            {"_id":"req_gql_plain","_type":"request","parentId":"wrk_1","name":"gqlplain","method":"POST","url":"https://a.io/gp",
              "body":{"mimeType":"application/graphql","text":"{ a }"},
              "authentication":{"type":"apikey","key":"K","value":"V","addTo":"queryParams","disabled":true}},
            {"_id":"req_form","_type":"request","parentId":"wrk_1","name":"form","method":"POST","url":"https://a.io/f",
              "body":{"mimeType":"application/x-www-form-urlencoded","params":[{"name":"a","value":"1"}]},
              "authentication":{"type":"oauth2","grantType":"password","accessTokenUrl":"https://a.io/t","clientId":"c",
                "clientSecret":"s","scope":"all","username":"u","password":"p"}},
            {"_id":"req_multi","_type":"request","parentId":"wrk_1","name":"multi","method":"POST","url":"https://a.io/m",
              "body":{"mimeType":"multipart/form-data","params":[{"name":"f","value":"v"}]},
              "authentication":{"type":"digest","username":"u","password":"p"}},
            {"_id":"req_text","_type":"request","parentId":"wrk_1","name":"text","method":"POST","url":"https://a.io/x",
              "body":{"mimeType":"text/plain","text":"hello"},
              "authentication":{"type":"oauth2"}},
            {"_id":"req_empty","_type":"request","parentId":"wrk_1","name":"empty","method":"GET","url":"https://a.io/e",
              "body":{"mimeType":"","text":""},"authentication":{"type":"mystery"}},
            {"_id":"req_xml","_type":"request","parentId":"wrk_1","name":"xml","method":"POST","url":"https://a.io/xml",
              "body":{"mimeType":"application/xml","text":"<a/>"},"authentication":{"type":"apikey","key":"K","value":"V","addTo":"header"}},
            {"_id":"env_base","_type":"environment","parentId":"wrk_1","name":"Base Environment","data":{"base":"1"}},
            {"_id":"env_sub","_type":"environment","parentId":"env_base","name":"Prod","data":{"base":"2"}},
            {"_id":"env_bad","_type":"environment","parentId":"env_base","name":"Broken","data":"not an object"}"#,
        );
        let ws = import(&text).unwrap();
        assert_eq!(ws.len(), 1);
        let w = &ws[0];
        assert_eq!(w.name, "Main");
        let reqs: Vec<&RequestData> = w.items.iter().filter_map(|i| i.req()).collect();
        assert_eq!(reqs.len(), 8);
        assert!(reqs.iter().any(|r| r.method == "GET" && r.url == "https://a.io/j"));
        assert!(
            reqs.iter()
                .any(|r| r.body_kind == BodyKind::Graphql && r.body_vars.contains("\"x\""))
        );
        assert!(
            reqs.iter()
                .any(|r| r.body_kind == BodyKind::Graphql && r.body_text == "{ a }")
        );
        assert!(
            reqs.iter()
                .any(|r| r.body_kind == BodyKind::FormUrlEncoded && r.body_form.len() == 1)
        );
        assert!(
            reqs.iter()
                .any(|r| r.body_kind == BodyKind::Multipart && r.body_form[0].name == "f")
        );
        assert!(
            reqs.iter()
                .any(|r| r.body_kind == BodyKind::Text && r.body_text == "hello")
        );
        assert!(reqs.iter().any(|r| r.body_kind == BodyKind::Xml));
        assert!(reqs.iter().any(|r| r.auth.kind == AuthKind::Basic));
        assert!(
            reqs.iter()
                .any(|r| r.auth.kind == AuthKind::Bearer && r.auth.c == "Token")
        );
        assert!(
            reqs.iter()
                .any(|r| r.auth.kind == AuthKind::ApiKey && r.auth.c == "query" && r.auth.disabled)
        );
        assert!(
            reqs.iter()
                .any(|r| r.auth.kind == AuthKind::ApiKey && r.auth.c == "header")
        );
        assert!(reqs.iter().any(|r| r.auth.kind == AuthKind::OAuth2));
        assert!(reqs.iter().any(|r| r.auth.kind == AuthKind::Digest));
        let j = reqs.iter().find(|r| r.url == "https://a.io/j").unwrap();
        assert_eq!(j.method, "GET");
        assert!(!j.follow_redirects);
        assert_eq!(j.path_params[0].name, "id");
        assert!(w.items.iter().any(|i| i.is_folder() && i.name == "Nested"));
    }

    #[test]
    fn insomnia_environments_are_collected_as_sub_environments() {
        let text = export(
            r#"{"_id":"wrk_1","_type":"workspace","name":"Main"},
            {"_id":"env_base","_type":"environment","parentId":"wrk_1","name":"Base Environment","data":{"base":"1"}},
            {"_id":"env_sub","_type":"environment","parentId":"env_base","name":"Prod","data":{"base":"2"}}"#,
        );
        let ws = import(&text).unwrap();
        assert!(ws[0].base_env.contains("\"base\""));
        assert!(!ws[0].environments.is_empty());
    }

    #[test]
    fn curl_commands_import_as_a_single_request() {
        let ws = import("curl -X POST https://c.io/x -d a=1").unwrap();
        assert_eq!(ws[0].name, "Imported from curl");
        let ws = import("curl").unwrap();
        assert_eq!(ws[0].items[0].name, "curl request");
    }

    #[test]
    fn malformed_insomnia_exports_are_rejected_with_a_reason() {
        assert!(import("[1]").unwrap_err().contains("resources"));
        assert!(
            import(&export(r#"{"_type":"request","name":"x"}"#))
                .unwrap_err()
                .contains("no workspace")
        );
        assert!(import("{").unwrap_err().contains("Not valid JSON"));
    }
}
