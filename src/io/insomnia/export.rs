//! Writes a workspace as an Insomnia v4 export.

use super::*;

pub fn export_workspace(w: &Workspace) -> String {
    let mut res: Vec<Value> = vec![];
    let scope = if w.is_mock() { "mock-server" } else { "collection" };
    res.push(json!({"_id": w.id, "_type": "workspace", "parentId": null, "name": w.name, "description": w.description, "scope": scope}));
    // Mock routes as Insomnia writes them: the path is the route's name.
    for r in &w.mock_routes {
        res.push(json!({
            "_id": r.id, "_type": "mock_route", "parentId": w.id, "name": r.path, "method": r.method,
            "statusCode": r.status, "mimeType": r.content_type, "body": r.body, "disabled": !r.enabled,
        }));
    }
    let base_id = format!("env_base_{}", w.id);
    res.push(json!({
        "_id": base_id, "_type": "environment", "parentId": w.id, "name": "Base Environment",
        "data": serde_json::from_str::<Value>(&w.base_env).unwrap_or(json!({})),
    }));
    for e in &w.environments {
        res.push(json!({
            "_id": e.id, "_type": "environment", "parentId": e.parent.clone().unwrap_or_else(|| base_id.clone()),
            "name": e.name, "isPrivate": e.private,
            "data": serde_json::from_str::<Value>(&e.data).unwrap_or(json!({})),
        }));
    }
    // Certificate files are paths on this machine. The passphrase is left out, so it never reaches a file or a
    // Git remote; it is entered again after an import.
    for c in &w.client_certs {
        let bundle = crate::tls::is_bundle_path(&c.cert);
        res.push(json!({
            "_id": c.id, "_type": "client_certificate", "parentId": w.id, "host": c.host,
            "cert": if bundle { Value::Null } else { json!(c.cert) },
            "key": if bundle { Value::Null } else { json!(c.key) },
            "pfx": if bundle { json!(c.cert) } else { Value::Null },
            "disabled": !c.enabled,
        }));
    }
    // A folder's environment is an environment whose parent is the folder, as Insomnia writes it.
    for it in w.items.iter().filter(|i| i.is_folder()) {
        let env = w.folder_settings(&it.id).environment;
        if !env.is_empty() {
            res.push(json!({
                "_id": format!("env_fld_{}", it.id), "_type": "environment", "parentId": it.id, "name": it.name,
                "data": serde_json::from_str::<Value>(&env).unwrap_or(json!({})),
            }));
        }
    }
    for it in &w.items {
        let parent = it.parent.clone().unwrap_or_else(|| w.id.clone());
        match &it.kind {
            ItemKind::Folder => {
                let f = w.folder_settings(&it.id);
                res.push(json!({
                    "_id": it.id, "_type": "request_group", "parentId": parent, "name": it.name,
                    "headers": f.headers.iter().map(|p| json!({"name": p.name, "value": p.value, "description": p.description, "disabled": !p.enabled})).collect::<Vec<_>>(),
                    "authentication": auth_to_insomnia(&f.auth),
                    "preRequestScript": f.pre_script, "afterResponseScript": f.post_script,
                }))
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
                let auth = auth_to_insomnia(&r.auth);
                if r.proto == ReqProto::Ws {
                    res.push(json!({"_id": it.id, "_type": "websocket_request", "parentId": parent, "name": it.name, "url": r.url, "description": r.description, "headers": plist(&r.headers), "message": r.body_text}));
                    continue;
                }
                if r.proto == ReqProto::Grpc {
                    let mut grpc = json!({"_id": it.id, "_type": "grpc_request", "parentId": parent, "name": it.name, "url": r.url, "description": r.description, "metadata": plist(&r.headers), "body": {"text": r.body_text}, "protoFilePath": r.grpc_proto, "protoMethodName": r.grpc_method});
                    // Not Insomnia fields; Insomnia ignores them, and they keep these choices through Git Sync.
                    if !r.grpc_includes.is_empty() {
                        grpc["protoIncludePaths"] = json!(r.grpc_includes);
                    }
                    if r.grpc_reflect {
                        grpc["serverReflection"] = json!(true);
                    }
                    res.push(grpc);
                    continue;
                }
                let mut req = json!({
                    "_id": it.id, "_type": "request", "parentId": parent, "name": it.name,
                    "method": r.method, "url": r.url, "description": r.description, "preRequestScript": r.pre_script, "afterResponseScript": r.post_script,
                    "parameters": plist(&r.params), "pathParameters": plist(&r.path_params), "headers": plist(&r.headers),
                    "body": body, "authentication": auth,
                    "settingFollowRedirects": if r.follow_redirects { "global" } else { "off" },
                    "settingSendCookies": r.send_cookies, "settingStoreCookies": r.store_cookies,
                });
                // Not an Insomnia field; Insomnia ignores it, and it keeps a request's own proxy through Git Sync.
                if let Some(proxy) = &r.proxy {
                    req["settingProxy"] = json!(proxy);
                }
                res.push(req);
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

/// The `authentication` object Insomnia writes for an auth setting.
fn auth_to_insomnia(a: &Auth) -> Value {
    match a.kind {
        AuthKind::None => json!({}),
        AuthKind::Inherit => json!({"type": "inherit"}),
        AuthKind::OAuth2 => {
            json!({"type": "oauth2", "grantType": a.g, "accessTokenUrl": a.a, "clientId": a.b, "clientSecret": a.c, "scope": a.d, "username": a.e, "password": a.f, "disabled": a.disabled})
        }
        AuthKind::Digest => {
            json!({"type": "digest", "username": a.a, "password": a.b, "disabled": a.disabled})
        }
        AuthKind::Basic => {
            json!({"type": "basic", "username": a.a, "password": a.b, "disabled": a.disabled})
        }
        AuthKind::Bearer => {
            json!({"type": "bearer", "token": a.b, "prefix": a.c, "disabled": a.disabled})
        }
        AuthKind::ApiKey => {
            json!({"type": "apikey", "key": a.a, "value": a.b, "addTo": if a.c == "query" {"queryParams"} else {"header"}, "disabled": a.disabled})
        }
    }
}
