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
            // Never closed: skip this opener so a complete variable after it still becomes a pill.
            at = start + 2;
            continue;
        };
        let raw_inner = &text[start + 2..start + 2 + end_rel];
        if raw_inner.contains("{{") || raw_inner.contains("{%") {
            // Another opener comes before the close, so this one is not a complete variable.
            at = start + 2;
            continue;
        }
        let end = start + 2 + end_rel + 2;
        let src = &text[start..end];
        let inner = raw_inner.trim();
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

/// The line shown under the URL bar while the pointer is over a pill: what it resolves to, or why it is red.
pub(crate) fn pill_preview_text(raw: &str, missing: bool, env: &serde_json::Value) -> String {
    if raw.starts_with("{%") {
        return format!("{raw} is evaluated each time the request is sent");
    }
    if missing {
        return format!("{raw} is not defined in the active environment");
    }
    format!("{raw} → {}", interpolate(raw, env))
}

/// An unfinished `{{ variable` or `{% tag` just before the cursor: where it starts, whether it is a tag, and the
/// suggestions for what has been typed so far (at most eight variables). `None` outside a template or with nothing
/// to suggest.
pub(crate) fn template_suggestions(before: &str, env: &serde_json::Value) -> Option<(usize, bool, Vec<String>)> {
    // The nearer of an unfinished `{{` and `{%` is the one being completed.
    let (start, tag) = match (before.rfind("{{"), before.rfind("{%")) {
        (Some(v), Some(t)) if t > v => (t, true),
        (Some(v), _) => (v, false),
        (None, Some(t)) => (t, true),
        (None, None) => return None,
    };
    let close = if tag { "%}" } else { "}}" };
    if before[start..].contains(close) {
        return None;
    }
    let query = before[start + 2..].trim().trim_start_matches("_.").to_lowercase();
    let items: Vec<String> = if tag {
        BUILT_IN_TAGS
            .iter()
            .filter(|t| t.contains(&query))
            .map(|t| t.to_string())
            .collect()
    } else {
        let mut all = vec![];
        env_paths(env, "", 0, &mut all);
        all.sort();
        all.into_iter()
            .filter(|p| p.trim_start_matches("_.").to_lowercase().contains(&query))
            .take(8)
            .collect()
    };
    (!items.is_empty()).then_some((start, tag, items))
}

/// Dotted paths of every leaf/branch in an environment object, as `_.a.b`.
pub(crate) fn env_paths(v: &serde_json::Value, prefix: &str, depth: usize, out: &mut Vec<String>) {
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
    let name = if s.auto_theme {
        if system_dark { &s.dark_theme } else { &s.light_theme }
    } else if s.theme.is_empty() {
        // settings saved before themes existed: fall back to the old dark flag
        if s.dark { "default" } else { "default-light" }
    } else {
        &s.theme
    };
    crate::ui::current_theme(name).to_string()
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
        body_text: "{\n  \"name\": \"rustomnia\"\n}".into(),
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
    fn the_pill_preview_says_what_a_pill_resolves_to() {
        use super::pill_preview_text;
        let env = serde_json::json!({"base": "https://api.test"});
        assert_eq!(
            pill_preview_text("{{ _.base }}", false, &env),
            "{{ _.base }} → https://api.test"
        );
        assert!(pill_preview_text("{{ nope }}", true, &env).contains("not defined"));
        assert!(pill_preview_text("{% uuid %}", false, &env).contains("each time"));
    }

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

    fn labels(text: &str, env: &serde_json::Value) -> Vec<(String, String)> {
        pillify(text, env)
            .tokens()
            .iter()
            .map(|t| (t.token().id().to_string(), t.token().label().to_string()))
            .collect()
    }

    #[test]
    fn an_unterminated_opener_does_not_hide_later_pills() {
        let env = serde_json::json!({"host": "h"});
        // `{%` never closes; the complete variable after it must still become a pill.
        let c = pillify("{% uuid {{ _.host }}", &env);
        assert_eq!(labels("{% uuid {{ _.host }}", &env), vec![("ok".into(), "host".into())]);
        assert_eq!(c.text().as_ref(), "{% uuid {{ _.host }}");
        assert_eq!(
            labels("{{ a {{ _.host }} {{ nope", &env),
            vec![("ok".into(), "host".into())]
        );
    }

    #[test]
    fn empty_or_blank_braces_are_plain_text() {
        let env = serde_json::json!({});
        assert!(labels("{{ }} {%  %} {{   }}", &env).is_empty());
        assert!(labels("{{}}{%%}", &env).is_empty());
    }

    #[test]
    fn a_variable_with_no_name_after_the_prefix_is_plain_text() {
        let env = serde_json::json!({});
        assert!(labels("{{ _. }} {{ _.  }}", &env).is_empty());
    }

    #[test]
    fn braces_split_across_a_newline_are_not_pills() {
        let env = serde_json::json!({"c": 1});
        let text = "{{ a\nb }} {{ _.c }}";
        assert_eq!(labels(text, &env), vec![("ok".into(), "c".into())]);
    }

    #[test]
    fn multibyte_text_around_pills_keeps_every_character() {
        let env = serde_json::json!({"x": "1"});
        let text = "héllo 🙂 {{ _.x }} ünï {% uuid %} ✓{{nope}}ß";
        let c = pillify(text, &env);
        assert_eq!(c.text().as_ref(), text);
        assert_eq!(
            labels(text, &env),
            vec![
                ("ok".into(), "x".into()),
                ("ok".into(), "uuid".into()),
                ("missing".into(), "nope".into()),
            ]
        );
    }

    #[test]
    fn a_tag_keeps_its_full_name_and_a_variable_drops_the_prefix() {
        let env = serde_json::json!({"x": "1"});
        assert_eq!(labels("{% _.x %}", &env), vec![("ok".into(), "_.x".into())]);
        assert_eq!(labels("{{_.x}}", &env), vec![("ok".into(), "x".into())]);
        assert_eq!(labels("{{x}}", &env), vec![("ok".into(), "x".into())]);
    }

    #[test]
    fn mismatched_closers_do_not_pill() {
        let env = serde_json::json!({"x": "1"});
        assert!(labels("{{ x %}", &env).is_empty());
        assert!(labels("{% x }}", &env).is_empty());
    }

    proptest::proptest! {
        #[test]
        fn pillify_never_changes_the_text_or_panics(
            text in "[{}%_ a\\né🙂\n]{0,40}"
        ) {
            let env = serde_json::json!({"a": "1"});
            let c = pillify(&text, &env);
            proptest::prop_assert_eq!(c.text().as_ref(), text.as_str());
        }
    }
}

#[cfg(test)]
mod env_path_tests {
    use super::env_paths;

    fn paths(v: &serde_json::Value, prefix: &str) -> Vec<String> {
        let mut out = vec![];
        env_paths(v, prefix, 0, &mut out);
        out.sort();
        out
    }

    #[test]
    fn arrays_and_scalars_are_leaves_not_branches() {
        assert_eq!(paths(&serde_json::json!({"a": [{"b": 1}]}), ""), vec!["_.a"]);
        assert_eq!(paths(&serde_json::json!({"a": "text", "n": 3}), ""), vec!["_.a", "_.n"]);
    }

    #[test]
    fn an_empty_object_has_no_paths() {
        assert!(paths(&serde_json::json!({}), "").is_empty());
        assert!(paths(&serde_json::json!({"a": {}}), "").len() == 1);
    }

    #[test]
    fn a_prefix_is_joined_without_the_underscore_root() {
        assert_eq!(paths(&serde_json::json!({"b": {"c": 1}}), "x"), vec!["x.b", "x.b.c"]);
    }

    #[test]
    fn keys_with_dots_or_spaces_are_kept_verbatim() {
        assert_eq!(
            paths(&serde_json::json!({"a.b": 1, "c d": {"e": 2}}), ""),
            vec!["_.a.b", "_.c d", "_.c d.e"]
        );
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
        assert_eq!(effective_theme(&s, false), "default-light");
    }

    #[test]
    fn insomnias_own_themes_saved_by_earlier_builds_become_the_defaults() {
        let mut s = settings();
        for (old, now) in [
            ("studio-light", "default-light"),
            ("purple", "default-light"),
            ("hyper", "default"),
            ("studio-colorful", "default"),
            ("legacy", "default"),
            ("one-dark", "one-dark"),
        ] {
            s.theme = old.into();
            assert_eq!(effective_theme(&s, false), now);
        }
    }

    #[test]
    fn env_paths_stop_at_depth_three() {
        let mut out = vec![];
        env_paths(&serde_json::json!({"a": {"b": {"c": {"d": 1}}}}), "", 0, &mut out);
        out.sort();
        assert_eq!(out, vec!["_.a", "_.a.b", "_.a.b.c", "_.a.b.c.d"]);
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
