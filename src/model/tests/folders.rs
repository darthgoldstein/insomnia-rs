//! Folder settings: headers, auth and scripts that the requests inside a folder inherit.
use super::*;

fn folder(ws: &mut Workspace, id: &str, parent: Option<&str>) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: id.into(),
        expanded: true,
        kind: ItemKind::Folder,
    });
}

fn request(ws: &mut Workspace, id: &str, parent: Option<&str>, r: RequestData) {
    ws.items.push(Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: id.into(),
        expanded: false,
        kind: ItemKind::Request(Box::new(r)),
    });
}

fn settings(headers: Vec<Pair>, auth: Auth, pre: &str, post: &str) -> FolderSettings {
    FolderSettings {
        headers,
        auth,
        pre_script: pre.into(),
        post_script: post.into(),
        environment: String::new(),
    }
}

#[test]
fn a_request_with_no_folder_is_sent_as_it_is() {
    let mut ws = Workspace::new("w");
    let mut r = RequestData::default();
    r.headers = vec![Pair::new("Accept", "a"), Pair::new("Accept", "b")];
    r.pre_script = "p".into();
    r.post_script = "q".into();
    request(&mut ws, "r", None, r.clone());
    let e = ws.effective_request("r").unwrap();
    assert_eq!(e.headers.len(), 2, "duplicate request headers are kept");
    assert_eq!((e.pre_script.as_str(), e.post_script.as_str()), ("p", "q"));
}

#[test]
fn folder_headers_come_first_and_a_request_header_overrides_the_same_name() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "f", None);
    ws.folders.insert(
        "f".into(),
        settings(
            vec![Pair::new("X-Team", "folder"), Pair::new("X-Trace", "folder")],
            Auth::default(),
            "",
            "",
        ),
    );
    let mut r = RequestData::default();
    r.headers = vec![Pair::new("x-team", "request")];
    request(&mut ws, "r", Some("f"), r);
    let names: Vec<(String, String)> = ws
        .effective_request("r")
        .unwrap()
        .headers
        .into_iter()
        .map(|h| (h.name, h.value))
        .collect();
    assert_eq!(
        names,
        vec![("X-Trace".into(), "folder".into()), ("x-team".into(), "request".into())]
    );
}

#[test]
fn an_inner_folder_overrides_an_outer_one_and_disabled_headers_do_not_override() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "outer", None);
    folder(&mut ws, "inner", Some("outer"));
    ws.folders.insert(
        "outer".into(),
        settings(
            vec![Pair::new("A", "outer"), Pair::new("B", "outer")],
            Auth::default(),
            "",
            "",
        ),
    );
    let mut off = Pair::new("B", "off");
    off.enabled = false;
    ws.folders.insert(
        "inner".into(),
        settings(vec![Pair::new("A", "inner"), off], Auth::default(), "", ""),
    );
    request(&mut ws, "r", Some("inner"), RequestData::default());
    let got: Vec<(String, String)> = ws
        .effective_request("r")
        .unwrap()
        .headers
        .into_iter()
        .filter(|h| h.enabled)
        .map(|h| (h.name, h.value))
        .collect();
    assert_eq!(got, vec![("B".into(), "outer".into()), ("A".into(), "inner".into())]);
}

#[test]
fn inherited_auth_comes_from_the_nearest_folder_that_sets_one() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "outer", None);
    folder(&mut ws, "inner", Some("outer"));
    folder(&mut ws, "leaf", Some("inner"));
    let bearer = Auth {
        kind: AuthKind::Bearer,
        b: "outer-token".into(),
        ..Default::default()
    };
    ws.folders.insert("outer".into(), settings(vec![], bearer, "", ""));
    // `inner` does not set auth, so `leaf` inherits the outer folder's
    ws.folders
        .insert("leaf".into(), settings(vec![], Auth::default(), "", ""));
    let inherit = RequestData {
        auth: Auth {
            kind: AuthKind::Inherit,
            ..Default::default()
        },
        ..Default::default()
    };
    request(&mut ws, "r", Some("leaf"), inherit.clone());
    let e = ws.effective_request("r").unwrap();
    assert_eq!((e.auth.kind, e.auth.b.as_str()), (AuthKind::Bearer, "outer-token"));

    // A nearer folder with its own auth wins.
    let basic = Auth {
        kind: AuthKind::Basic,
        a: "user".into(),
        ..Default::default()
    };
    ws.folders.insert("inner".into(), settings(vec![], basic, "", ""));
    request(&mut ws, "s", Some("leaf"), inherit.clone());
    assert_eq!(ws.effective_request("s").unwrap().auth.kind, AuthKind::Basic);

    // Nothing above sets auth: inherit means none.
    request(&mut ws, "t", None, inherit);
    assert_eq!(ws.effective_request("t").unwrap().auth.kind, AuthKind::None);
}

#[test]
fn folder_scripts_wrap_the_request_scripts_outermost_first_before_and_innermost_first_after() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "outer", None);
    folder(&mut ws, "inner", Some("outer"));
    ws.folders.insert(
        "outer".into(),
        settings(vec![], Auth::default(), "pre-outer", "post-outer"),
    );
    ws.folders
        .insert("inner".into(), settings(vec![], Auth::default(), "", "post-inner"));
    let mut r = RequestData::default();
    r.pre_script = "pre-request".into();
    r.post_script = "post-request".into();
    request(&mut ws, "r", Some("inner"), r);
    let e = ws.effective_request("r").unwrap();
    assert_eq!(e.pre_script, "pre-outer\npre-request");
    assert_eq!(e.post_script, "post-request\npost-inner\npost-outer");
}

#[test]
fn a_folder_that_is_not_a_request_has_no_effective_request() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "f", None);
    assert!(ws.effective_request("f").is_none());
    assert!(ws.effective_request("missing").is_none());
}

#[test]
fn removing_or_duplicating_a_folder_keeps_its_settings_with_the_right_folder() {
    let mut ws = Workspace::new("w");
    folder(&mut ws, "f", None);
    ws.folders
        .insert("f".into(), settings(vec![Pair::new("X", "1")], Auth::default(), "", ""));
    let copy = ws.duplicate_item("f", None).unwrap();
    assert_eq!(ws.folder_settings(&copy).headers.len(), 1);
    ws.remove_item("f");
    assert!(!ws.folders.contains_key("f"));
    assert!(ws.folders.contains_key(&copy));
}
