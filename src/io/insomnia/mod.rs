//! Insomnia v4 exports: writing a workspace and reading one back.

#![allow(clippy::field_reassign_with_default)]

mod export;
pub use export::*;
mod import;
pub(crate) use import::import_value;
pub use import::*;

use super::*;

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
              "settingFollowRedirects":"off","settingSendCookies":false,"settingStoreCookies":false,"preRequestScript":"a","afterResponseScript":"b","description":"x",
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
        assert!(!j.send_cookies && !j.store_cookies);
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

    #[test]
    fn per_request_cookie_switches_survive_an_export_and_import() {
        let text = export(
            r#"{"_id":"wrk_1","_type":"workspace","name":"Main","description":"d"},
            {"_id":"req_1","_type":"request","parentId":"wrk_1","name":"r","method":"GET","url":"https://a.io/r"}"#,
        );
        let mut w = import(&text).unwrap().pop().unwrap();
        let r = w.items.iter_mut().find_map(|i| i.req_mut()).unwrap();
        r.send_cookies = false;
        r.store_cookies = false;
        let back = import(&export_workspace(&w)).unwrap().pop().unwrap();
        let r = back.items.iter().find_map(|i| i.req()).unwrap();
        assert!(!r.send_cookies && !r.store_cookies);
    }

    #[test]
    fn folder_settings_and_inherited_auth_survive_an_export_and_import() {
        let text = export(
            r#"{"_id":"wrk_1","_type":"workspace","name":"Main","description":"d"},
            {"_id":"fld_1","_type":"request_group","parentId":"wrk_1","name":"G","headers":[{"name":"X-A","value":"1"}],
             "authentication":{"type":"bearer","token":"t","prefix":"Bearer"},"preRequestScript":"pre();","afterResponseScript":"post();"},
            {"_id":"req_1","_type":"request","parentId":"fld_1","name":"r","method":"GET","url":"https://a.io/r","authentication":{"type":"inherit"}}"#,
        );
        let w = import(&text).unwrap().pop().unwrap();
        let g = w.items.iter().find(|i| i.name == "G").unwrap();
        let f = w.folder_settings(&g.id);
        assert_eq!(f.headers[0].name, "X-A");
        assert_eq!((f.auth.kind, f.auth.b.as_str()), (AuthKind::Bearer, "t"));
        assert_eq!(f.pre_script, "pre();");
        let back = import(&export_workspace(&w)).unwrap().pop().unwrap();
        let g = back.items.iter().find(|i| i.name == "G").unwrap();
        assert_eq!(back.folder_settings(&g.id).post_script, "post();");
        assert_eq!(back.folder_settings(&g.id).auth.b, "t");
        assert!(
            back.items
                .iter()
                .any(|i| i.req().is_some_and(|r| r.auth.kind == AuthKind::Inherit))
        );
    }

    #[test]
    fn nested_environments_private_flags_and_folder_environments_survive_an_export_and_import() {
        let text = export(
            r#"{"_id":"wrk_1","_type":"workspace","name":"Main","description":"d"},
            {"_id":"env_base","_type":"environment","parentId":"wrk_1","name":"Base Environment","data":{"host":"base"}},
            {"_id":"env_dev","_type":"environment","parentId":"env_base","name":"dev","isPrivate":true,"data":{"host":"dev"}},
            {"_id":"env_staging","_type":"environment","parentId":"env_dev","name":"staging","data":{"host":"staging"}},
            {"_id":"fld_1","_type":"request_group","parentId":"wrk_1","name":"G"},
            {"_id":"env_fld_1","_type":"environment","parentId":"fld_1","name":"G","data":{"folder":"yes"}},
            {"_id":"req_1","_type":"request","parentId":"fld_1","name":"r","method":"GET","url":"https://a.io/r"}"#,
        );
        let w = import(&text).unwrap().pop().unwrap();
        let dev = w.environments.iter().find(|e| e.name == "dev").unwrap();
        let staging = w.environments.iter().find(|e| e.name == "staging").unwrap();
        assert!(dev.private, "isPrivate is read");
        assert_eq!(
            dev.parent, None,
            "a sub-environment directly under the base has no parent"
        );
        assert_eq!(
            staging.parent.as_deref(),
            Some(dev.id.as_str()),
            "nesting follows parentId"
        );
        let g = w.items.iter().find(|i| i.name == "G").unwrap();
        assert!(w.folder_settings(&g.id).environment.contains("\"folder\": \"yes\""));

        let back = import(&export_workspace(&w)).unwrap().pop().unwrap();
        let dev = back.environments.iter().find(|e| e.name == "dev").unwrap();
        let staging = back.environments.iter().find(|e| e.name == "staging").unwrap();
        assert!(dev.private);
        assert_eq!(staging.parent.as_deref(), Some(dev.id.as_str()));
        let g = back.items.iter().find(|i| i.name == "G").unwrap();
        assert!(back.folder_settings(&g.id).environment.contains("folder"));
    }

    #[test]
    fn a_sub_environment_whose_parent_is_not_an_environment_sits_under_the_base() {
        // Its parent is a request in the same workspace, so the environment is kept but has no parent to nest in.
        let text = export(
            r#"{"_id":"wrk_1","_type":"workspace","name":"Main","description":"d"},
            {"_id":"req_1","_type":"request","parentId":"wrk_1","name":"R","url":"https://x.test","method":"GET"},
            {"_id":"env_orphan","_type":"environment","parentId":"req_1","name":"orphan","data":{"k":1}}"#,
        );
        let w = import(&text).unwrap().pop().unwrap();
        let orphan = w
            .environments
            .iter()
            .find(|e| e.name == "orphan")
            .expect("the orphan is imported");
        assert_eq!(orphan.parent, None, "a parent that is not an environment is dropped");
    }
}
