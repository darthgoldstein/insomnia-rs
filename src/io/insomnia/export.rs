//! Writes a workspace as an Insomnia v4 export.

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
                    "settingSendCookies": r.send_cookies, "settingStoreCookies": r.store_cookies,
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
