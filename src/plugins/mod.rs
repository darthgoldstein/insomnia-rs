//! Plugins: `*.js` files in the plugins folder, run in the embedded JS engine. They follow the shape of Insomnia
//! plugins (`module.exports.requestHooks / responseHooks / templateTags`) and get a context with the commonly used
//! request/response helpers. There is no Node runtime: `require()` gives a sandboxed `path`, a `crypto` with
//! hashes, HMAC and random bytes, a read-only `fs` limited to the plugins folder, and the other plugin files by
//! relative path. Any other module is refused.

mod example;
mod native;
pub use example::*;
mod prelude;
#[cfg(test)]
mod sandbox_tests;
use prelude::*;

use boa_engine::{Context, Source};
use serde_json::{Value, json};

/// The plugins folder. Under test it sits in the test's own app folder, so no test reads the
/// plugins installed on the machine.
pub fn dir() -> std::path::PathBuf {
    if cfg!(test) {
        crate::model::app_dir().join("plugins")
    } else {
        user_dir()
    }
}

/// The plugins folder in the user's data directory.
fn user_dir() -> std::path::PathBuf {
    dirs::data_dir().unwrap_or_default().join("insomnia-rs").join("plugins")
}

#[cfg(test)]
mod dir_tests {
    use super::*;

    #[test]
    fn the_user_plugins_folder_is_in_the_data_directory() {
        assert!(user_dir().ends_with("insomnia-rs/plugins"));
    }

    #[test]
    fn tests_use_a_plugins_folder_of_their_own() {
        assert!(dir().starts_with(std::env::temp_dir()));
        assert!(dir().ends_with("plugins"));
    }
}

/// The plugins that are switched on: `list` without the file names in `disabled`.
pub fn without_disabled(list: Vec<(String, String)>, disabled: &[String]) -> Vec<(String, String)> {
    list.into_iter().filter(|(name, _)| !disabled.contains(name)).collect()
}

/// The plugins in `folder`, as `load` returns them.
pub fn load_from(folder: &std::path::Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("js"))
        .filter_map(|e| {
            Some((
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read_to_string(e.path()).ok()?,
            ))
        })
        .collect();
    v.sort();
    v
}

#[derive(Debug, Default)]
pub struct PluginOut {
    pub request: Value,
    pub env: Value,
    pub logs: Vec<String>,
    pub result: Option<String>,
    pub found: bool,
    pub error: Option<String>,
}

fn run(phase: &str, plugins: &[(String, String)], mut input: Value) -> PluginOut {
    input["phase"] = json!(phase);
    let root = dir();
    input["pluginDir"] = json!(root.display().to_string().replace('\\', "/"));
    let sources = Value::Array(plugins.iter().map(|(n, c)| json!([n, c])).collect());
    let src = PRELUDE
        .replace("__INPUT__", &js_string(&input.to_string()))
        .replace("__SOURCES__", &js_string(&sources.to_string()));
    let fallback = input.clone();
    let worker_fallback = fallback.clone();
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || {
            let mut ctx = Context::default();
            ctx.runtime_limits_mut().set_loop_iteration_limit(2_000_000);
            ctx.runtime_limits_mut().set_recursion_limit(256);
            let prelude = native::install(&mut ctx, &root)
                .and_then(|()| ctx.eval(Source::from_bytes(src.as_bytes())))
                .map(|_| ());
            let _ = ctx.run_jobs();
            let finished = prelude.and_then(|()| ctx.eval(Source::from_bytes("__finish()")));
            finish(
                finished.map(|v| v.as_string().map(|s| s.to_std_string_escaped()).unwrap_or_default()),
                &worker_fallback,
            )
        })
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or_else(|| crashed(&fallback))
}

/// Turn the engine's final output, or the error that stopped it, into a plugin result.
fn finish<E: std::fmt::Display>(text: Result<String, E>, fallback: &Value) -> PluginOut {
    match text {
        Ok(s) => from_output(&s),
        Err(e) => PluginOut {
            error: Some(format!("{e}")),
            request: fallback["request"].clone(),
            env: fallback["environment"].clone(),
            ..Default::default()
        },
    }
}

fn from_output(text: &str) -> PluginOut {
    match serde_json::from_str::<Value>(text) {
        Ok(o) => PluginOut {
            request: o["request"].clone(),
            env: o["env"].clone(),
            logs: o["logs"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            result: o["result"].as_str().map(String::from),
            found: o["found"].as_bool().unwrap_or(false),
            error: o["error"].as_str().map(String::from),
        },
        Err(e) => PluginOut {
            error: Some(format!("plugin result unreadable: {e}")),
            ..Default::default()
        },
    }
}

/// The worker thread panicked or never started, so the request passes through unchanged.
fn crashed(fallback: &Value) -> PluginOut {
    PluginOut {
        error: Some("plugin engine crashed".into()),
        request: fallback["request"].clone(),
        env: fallback["environment"].clone(),
        ..Default::default()
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::*;

    #[test]
    fn engine_errors_are_reported_as_plugin_errors() {
        let out = finish::<String>(
            Err("boom".into()),
            &json!({"request": {"url": "u"}, "environment": {"k": 1}}),
        );
        assert_eq!(out.error.as_deref(), Some("boom"));
    }

    #[test]
    fn unreadable_output_is_reported() {
        let out = from_output("{ nope");
        assert!(out.error.is_some_and(|e| e.starts_with("plugin result unreadable")));
    }

    #[test]
    fn output_fills_every_field() {
        let out = from_output(
            r#"{"request":{"url":"u"},"env":{"k":1},"logs":["x",2],"result":"r","found":true,"error":null}"#,
        );
        assert_eq!(out.request["url"], "u");
        assert_eq!(out.env["k"], 1);
        assert_eq!(out.logs, vec!["x".to_string()]);
        assert_eq!(out.result.as_deref(), Some("r"));
        assert!(out.found);
        assert!(out.error.is_none());
    }

    #[test]
    fn a_crashed_engine_passes_the_request_through() {
        let fallback = json!({"request": {"url": "keep"}, "environment": {"k": 3}});
        let out = crashed(&fallback);
        assert_eq!(out.request["url"], "keep");
        assert_eq!(out.env["k"], 3);
        assert_eq!(out.error.as_deref(), Some("plugin engine crashed"));
    }
}

pub fn request_hooks(plugins: &[(String, String)], request: Value, env: Value) -> PluginOut {
    run("request", plugins, json!({ "request": request, "environment": env }))
}

pub fn response_hooks(plugins: &[(String, String)], request: Value, response: Value, env: Value) -> PluginOut {
    run(
        "response",
        plugins,
        json!({ "request": request, "response": response, "environment": env }),
    )
}

/// `None` when no plugin defines a tag called `name`.
pub fn render_tag(
    plugins: &[(String, String)],
    name: &str,
    args: Vec<String>,
    env: Value,
) -> Option<Result<String, String>> {
    let o = run(
        "tag",
        plugins,
        json!({ "request": { "url": "", "method": "GET", "headers": [], "body": "" }, "environment": env, "tag": { "name": name, "args": args } }),
    );
    if let Some(e) = o.error {
        return if o.found { Some(Err(e)) } else { None };
    }
    if o.found {
        Some(Ok(o.result.unwrap_or_default()))
    } else {
        None
    }
}

/// Expand `{% name args %}` tags provided by plugins. Built-in tags are left for the normal interpolation.
pub fn expand_tags(s: &str, plugins: &[(String, String)], env: &Value) -> String {
    const BUILTIN: [&str; 4] = ["uuid", "now", "timestamp", "response"];
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("{%") {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find("%}") else {
            // no closing "%}": the rest of the text is left exactly as written
            rest = &rest[i..];
            break;
        };
        let tag = &rest[i..i + j + 2];
        let inner = rest[i + 2..i + j].trim();
        rest = &rest[i + j + 2..];
        let (name, args) = inner.split_once(char::is_whitespace).unwrap_or((inner, ""));
        if name.is_empty() || BUILTIN.contains(&name) {
            out.push_str(tag);
            continue;
        }
        let args = if args.trim().is_empty() {
            vec![]
        } else {
            crate::http::tag_args(args.trim())
        };
        match render_tag(plugins, name, args, env.clone()) {
            Some(Ok(v)) => out.push_str(&v),
            Some(Err(e)) => out.push_str(&format!("[plugin error: {e}]")),
            None => out.push_str(tag),
        }
    }
    out.push_str(rest);
    out
}

/// Quote a string as a JavaScript string literal. Serialising a `str` cannot fail, but the fallback keeps this panic-free.
fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::request_json;

    fn plugin(src: &str) -> Vec<(String, String)> {
        vec![("t.js".into(), src.into())]
    }

    #[test]
    fn request_and_response_hooks() {
        let p = plugin(
            "module.exports.requestHooks = [ (c) => { c.request.setHeader('X-P', 'v'); c.request.setUrl(c.request.getUrl() + '?p=1'); } ]; module.exports.responseHooks = [ (c) => console.log('code', c.response.getStatusCode()) ];",
        );
        let o = request_hooks(&p, request_json("http://a/x", "GET", &[], ""), json!({}));
        assert_eq!(o.error, None);
        assert_eq!(o.request["url"], "http://a/x?p=1");
        assert_eq!(o.request["headers"][0][0], "X-P");
        let o = response_hooks(
            &p,
            request_json("u", "GET", &[], ""),
            json!({"code": 204, "status": "No Content", "time": 1, "size": 0, "headers": [], "body": ""}),
            json!({}),
        );
        assert_eq!(o.logs, vec!["code 204"]);
    }

    #[test]
    fn template_tags_sync_async_and_errors() {
        let p = plugin(
            "module.exports.templateTags = [ {name:'up', run(c, s){ return String(s).toUpperCase(); }}, {name:'later', run: async (c, s) => { await null; return 'async:' + s; }}, {name:'bad', run(){ throw new Error('nope'); }} ];",
        );
        assert_eq!(
            render_tag(&p, "up", vec!["abc".into()], json!({})),
            Some(Ok("ABC".into()))
        );
        assert_eq!(
            render_tag(&p, "later", vec!["x".into()], json!({})),
            Some(Ok("async:x".into()))
        );
        assert!(matches!(render_tag(&p, "bad", vec![], json!({})), Some(Err(e)) if e.contains("nope")));
        assert_eq!(render_tag(&p, "missing", vec![], json!({})), None);
    }

    #[test]
    fn expands_tags_in_strings() {
        let p = plugin(
            "module.exports.templateTags = [ {name:'up', run(c, a, b){ return (a + (b||'')).toUpperCase(); }} ];",
        );
        assert_eq!(
            expand_tags("x/{% up 'ab', 'c' %}/{% uuid %}/{% nope %}", &p, &json!({})),
            "x/ABC/{% uuid %}/{% nope %}"
        );
        assert_eq!(expand_tags("plain", &p, &json!({})), "plain");
    }

    #[test]
    fn broken_plugins_do_not_break_others() {
        let p = vec![
            ("bad.js".into(), "this is not javascript (".into()),
            ("req.js".into(), "require('child_process')".into()),
            (
                "ok.js".into(),
                "module.exports.requestHooks = [(c) => c.request.setHeader('A','1')];".into(),
            ),
        ];
        let o = request_hooks(&p, request_json("u", "GET", &[], ""), json!({}));
        assert_eq!(o.request["headers"][0][0], "A");
        assert!(o.logs.iter().any(|l| l.contains("bad.js failed to load")));
        assert!(
            o.logs
                .iter()
                .any(|l| l.contains("require(\"child_process\") is not available"))
        );
    }
}
