//! Pure helpers used by the app: prompt pills, env path listing, theme choice, script output formatting and example data.
//! Kept free of view state so they can be unit tested directly.
use crate::model::*;
use crate::script;

/// Turn every complete `{{ var }}` / `{% tag %}` in `text` into an inline pill. Undefined variables get a
/// "missing" id so they can be drawn in the danger colour.
pub(super) fn pillify(text: &str, env: &serde_json::Value) -> gpui_component::input::InputContent {
    use gpui_component::input::{InlineToken, InputContent};
    let mut content = InputContent::new(text.to_string());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let (rel, is_tag) = match (rest.find("{{"), rest.find("{%")) {
            (None, None) => break,
            (Some(a), None) => (a, false),
            (None, Some(b)) => (b, true),
            (Some(a), Some(b)) => {
                if a <= b {
                    (a, false)
                } else {
                    (b, true)
                }
            }
        };
        let start = at + rel;
        let close = if is_tag { "%}" } else { "}}" };
        let Some(end_rel) = text[start + 2..].find(close) else {
            break;
        };
        let end = start + 2 + end_rel + 2;
        let src = &text[start..end];
        let inner = text[start + 2..start + 2 + end_rel].trim();
        if !inner.is_empty() && !src.chars().any(|c| c.is_control()) {
            let defined = is_tag || interpolate(src, env) != src;
            let label = if is_tag {
                inner.to_string()
            } else {
                inner.strip_prefix("_.").unwrap_or(inner).to_string()
            };
            let id = if defined { "ok" } else { "missing" };
            let tok = InlineToken::new(id, src.to_string()).with_label(label);
            if let Ok(c) = content.clone().with_token(start..end, tok) {
                content = c;
            }
        }
        at = end;
    }
    content
}

/// Dotted paths of every leaf/branch in an environment object, as `_.a.b`.
pub(super) fn env_paths(v: &serde_json::Value, prefix: &str, depth: usize, out: &mut Vec<String>) {
    if let serde_json::Value::Object(m) = v {
        for (k, val) in m {
            let path = if prefix.is_empty() {
                format!("_.{k}")
            } else {
                format!("{prefix}.{k}")
            };
            out.push(path.clone());
            if depth < 3 {
                env_paths(val, &path, depth + 1, out);
            }
        }
    }
}

pub(crate) fn effective_theme(s: &Settings, system_dark: bool) -> String {
    if s.auto_theme {
        if system_dark {
            s.dark_theme.clone()
        } else {
            s.light_theme.clone()
        }
    } else if s.theme.is_empty() {
        // settings saved before themes existed: fall back to the old dark flag
        (if s.dark { "default" } else { "studio-light" }).to_string()
    } else {
        s.theme.clone()
    }
}

/// Push Insomnia's tokens into gpui-component's global theme so its inputs and
/// editors match the rest of the UI (11px base font, hl-* borders).
pub(super) fn script_timeline(label: &str, out: &script::ScriptOut, tl: &mut Vec<(char, String)>) {
    for l in &out.logs {
        tl.push(('*', format!("[{label}] {l}")));
    }
    for (name, ok, msg) in &out.tests {
        if *ok {
            tl.push(('+', format!("✓ {name}")));
        } else {
            tl.push(('!', format!("✗ {name}: {msg}")));
        }
    }
    if let Some(e) = &out.error {
        tl.push(('!', format!("[{label}] {e}")));
    }
}

pub(super) fn seed_data(mut data: Data) -> Data {
    let mut w = Workspace::new("My Collection");
    w.base_env = "{\n  \"base_url\": \"https://httpbin.org\"\n}".into();
    let folder = new_id("fld");
    w.items.push(Item {
        id: folder.clone(),
        parent: None,
        name: "Examples".into(),
        expanded: true,
        kind: ItemKind::Folder,
    });
    let get = RequestData {
        url: "{{ _.base_url }}/get".into(),
        params: vec![Pair::new("hello", "world")],
        ..Default::default()
    };
    let get_id = new_id("req");
    w.items.push(Item {
        id: get_id.clone(),
        parent: Some(folder.clone()),
        name: "Get something".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(get)),
    });
    let post = RequestData {
        method: "POST".into(),
        url: "{{ _.base_url }}/post".into(),
        body_kind: BodyKind::Json,
        body_text: "{\n  \"name\": \"insomnia-rs\"\n}".into(),
        ..Default::default()
    };
    w.items.push(Item {
        id: new_id("req"),
        parent: Some(folder),
        name: "Post JSON".into(),
        expanded: true,
        kind: ItemKind::Request(Box::new(post)),
    });
    w.active_request = Some(get_id);
    data.workspaces.push(w);
    data
}

#[cfg(test)]
mod pill_tests {
    use super::{env_paths, pillify};

    #[test]
    fn pills_mark_defined_and_missing_variables() {
        let env = serde_json::json!({"base_url": "https://x.test"});
        let c = pillify("{{ _.base_url }}/a?b={{ nope }}&id={% uuid %}&open={{ ", &env);
        let t = c.tokens();
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].token().id().as_ref(), "ok");
        assert_eq!(t[0].token().label().as_ref(), "base_url");
        assert_eq!(t[1].token().id().as_ref(), "missing");
        assert_eq!(t[2].token().label().as_ref(), "uuid");
        assert_eq!(
            c.text().as_ref(),
            "{{ _.base_url }}/a?b={{ nope }}&id={% uuid %}&open={{ "
        );
    }

    #[test]
    fn env_paths_are_dotted() {
        let mut out = vec![];
        env_paths(&serde_json::json!({"a": {"b": 1}, "c": 2}), "", 0, &mut out);
        out.sort();
        assert_eq!(out, vec!["_.a", "_.a.b", "_.c"]);
    }
}

#[cfg(test)]
mod helper_tests {
    use super::{effective_theme, env_paths, script_timeline, seed_data};
    use crate::model::{Data, Settings};
    use crate::script::ScriptOut;

    fn settings() -> Settings {
        Settings {
            auto_theme: false,
            theme: String::new(),
            dark: false,
            light_theme: "light-x".into(),
            dark_theme: "dark-x".into(),
            ..Default::default()
        }
    }

    #[test]
    fn effective_theme_follows_system_when_auto() {
        let mut s = settings();
        s.auto_theme = true;
        assert_eq!(effective_theme(&s, true), "dark-x");
        assert_eq!(effective_theme(&s, false), "light-x");
    }

    #[test]
    fn effective_theme_uses_explicit_theme_or_legacy_dark_flag() {
        let mut s = settings();
        s.theme = "solarized".into();
        assert_eq!(effective_theme(&s, true), "solarized");
        s.theme.clear();
        s.dark = true;
        assert_eq!(effective_theme(&s, false), "default");
        s.dark = false;
        assert_eq!(effective_theme(&s, false), "studio-light");
    }

    #[test]
    fn env_paths_stop_at_depth_three() {
        let mut out = vec![];
        env_paths(&serde_json::json!({"a": {"b": {"c": {"d": 1}}}}), "", 0, &mut out);
        out.sort();
        assert_eq!(out, vec!["_.a", "_.a.b", "_.a.b.c", "_.a.b.c.d"]);
        // non-objects produce nothing
        let mut none = vec![];
        env_paths(&serde_json::json!([1, 2]), "", 0, &mut none);
        assert!(none.is_empty());
    }

    #[test]
    fn script_timeline_labels_logs_tests_and_errors() {
        let out = ScriptOut {
            request: serde_json::Value::Null,
            env: serde_json::Value::Null,
            logs: vec!["hello".into()],
            tests: vec![
                ("ok test".into(), true, String::new()),
                ("bad".into(), false, "expected 200".into()),
            ],
            error: Some("boom".into()),
        };
        let mut tl = vec![];
        script_timeline("pre", &out, &mut tl);
        let texts: Vec<(char, &str)> = tl.iter().map(|(c, s)| (*c, s.as_str())).collect();
        assert_eq!(
            texts,
            vec![
                ('*', "[pre] hello"),
                ('+', "✓ ok test"),
                ('!', "✗ bad: expected 200"),
                ('!', "[pre] boom"),
            ]
        );
    }

    #[test]
    fn seed_data_creates_an_example_collection() {
        let data = seed_data(Data::default());
        let ws = data.workspaces.first().expect("one seeded workspace");
        assert_eq!(ws.name, "My Collection");
        assert!(ws.base_env.contains("https://httpbin.org"));
        assert_eq!(ws.visible("").len(), 3, "folder plus two requests");
    }
}
