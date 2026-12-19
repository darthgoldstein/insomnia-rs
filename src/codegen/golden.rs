//! Golden-file tests for client code generation: every language × body kind × auth type.
//!
//! Each language has one committed file under `golden/`, holding the output for every case below.
//! A change to generator output fails the test with the diff; regenerate with
//! `UPDATE_GOLDEN=1 cargo test codegen::golden` and review the diff before committing.

use super::*;
use crate::http::Prepared;

const FILES: [&str; 9] = [
    include_str!("golden/0.txt"),
    include_str!("golden/1.txt"),
    include_str!("golden/2.txt"),
    include_str!("golden/3.txt"),
    include_str!("golden/4.txt"),
    include_str!("golden/5.txt"),
    include_str!("golden/6.txt"),
    include_str!("golden/7.txt"),
    include_str!("golden/8.txt"),
];

fn case(body: PreparedBody, auth: Option<(&str, &str)>) -> Prepared {
    let mut headers = vec![("X-Note".to_string(), "say \"hi\"".to_string())];
    if let Some((k, v)) = auth {
        headers.push((k.to_string(), v.to_string()));
    }
    Prepared {
        method: "POST".into(),
        url: "https://api.test/items?limit=5".into(),
        headers,
        body,
        digest: None,
        oauth: None,
    }
}

/// Every (body, auth) combination, with a label, in the order the golden files record them.
fn cases() -> Vec<(String, Prepared)> {
    let bodies = [
        ("no body", PreparedBody::None),
        ("json body", PreparedBody::Raw("{\"name\": \"it's\"}".into())),
        (
            "form body",
            PreparedBody::Form(vec![("a".into(), "1".into()), ("b".into(), "two words".into())]),
        ),
        (
            "multipart body",
            PreparedBody::Multipart(vec![("title".into(), "Report".into())]),
        ),
    ];
    let auths = [
        ("no auth", None),
        ("bearer", Some(("Authorization", "Bearer tok-123"))),
        ("basic", Some(("Authorization", "Basic dXNlcjpwYXNz"))),
    ];
    let mut out = vec![];
    for (bl, body) in &bodies {
        for (al, auth) in &auths {
            out.push((format!("{bl} / {al}"), case(body.clone(), *auth)));
        }
    }
    out
}

fn render(lang: usize) -> String {
    let mut s = String::new();
    for (label, p) in cases() {
        s.push_str(&format!("=== {label}\n"));
        s.push_str(&generate(lang, &p));
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s.push('\n');
    }
    s
}

/// Compare every generated sample with its committed golden file. With `update`, the golden files
/// under `root` are rewritten instead.
fn check_goldens(update: bool, root: &str) {
    assert_eq!(FILES.len(), LANGS.len(), "one golden file per language");
    for (lang, committed) in FILES.iter().enumerate() {
        let generated = render(lang);
        if update {
            let path = format!("{root}/src/codegen/golden/{lang}.txt");
            std::fs::write(&path, &generated).expect("write golden file");
            continue;
        }
        assert_eq!(
            generated.as_str(),
            *committed,
            "{} output changed; regenerate with UPDATE_GOLDEN=1 and review the diff",
            LANGS[lang]
        );
    }
}

#[test]
fn every_language_matches_its_golden_file() {
    check_goldens(std::env::var_os("UPDATE_GOLDEN").is_some(), env!("CARGO_MANIFEST_DIR"));
}

#[test]
fn regenerating_writes_each_golden_file_under_the_given_root() {
    let root = std::env::temp_dir().join(format!("insomnia-golden-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src/codegen/golden")).expect("golden folder");
    check_goldens(true, root.to_str().expect("utf-8 path"));
    for (lang, _) in FILES.iter().enumerate() {
        let written = std::fs::read_to_string(root.join(format!("src/codegen/golden/{lang}.txt"))).expect("written");
        assert_eq!(written, render(lang), "{}", LANGS[lang]);
    }
    let _ = std::fs::remove_dir_all(&root);
}
