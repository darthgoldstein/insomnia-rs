//! Plugins: `*.js` files in the plugins folder, run in the embedded JS engine. They follow the shape of Insomnia
//! plugins (`module.exports.requestHooks / responseHooks / templateTags`) and get a context with the commonly used
//! request/response helpers. There is no Node runtime, so `require()` is unavailable.
use boa_engine::{Context, Source};
use serde_json::{Value, json};

pub fn dir() -> std::path::PathBuf {
    dirs::data_dir().unwrap_or_default().join("insomnia-rs").join("plugins")
}

/// (file name, source) for every plugin, sorted by name.
pub fn load() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(dir())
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

pub const EXAMPLE_NAME: &str = "example-plugin.js";
pub const EXAMPLE: &str = r#"// Example insomnia-rs plugin. Edit it, or add more *.js files next to it.
module.exports.requestHooks = [
  (context) => {
    context.request.setHeader('X-Plugin', 'example');
  },
];

module.exports.responseHooks = [
  (context) => {
    console.log('response status was', context.response.getStatusCode());
  },
];

module.exports.templateTags = [
  {
    name: 'shout',
    displayName: 'Shout',
    description: 'Upper-cases its argument',
    args: [{ displayName: 'Text', type: 'string' }],
    run(context, text) {
      return String(text).toUpperCase() + '!';
    },
  },
];
"#;

#[derive(Debug, Default)]
pub struct PluginOut {
    pub request: Value,
    pub env: Value,
    pub logs: Vec<String>,
    pub result: Option<String>,
    pub found: bool,
    pub error: Option<String>,
}

const PRELUDE: &str = r#"
(function () {
  const input = JSON.parse(__INPUT__);
  const sources = JSON.parse(__SOURCES__);
  const logs = [];
  const fmt = (v) => { try { return typeof v === 'string' ? v : JSON.stringify(v); } catch (e) { return String(v); } };
  const console = { log: (...a) => logs.push(a.map(fmt).join(' ')), info: (...a) => logs.push(a.map(fmt).join(' ')), warn: (...a) => logs.push('warn: ' + a.map(fmt).join(' ')), error: (...a) => logs.push('error: ' + a.map(fmt).join(' ')) };
  const env = input.environment || {};
  const rq = input.request;
  const hdrs = rq.headers.map((h) => ({ name: h[0], value: h[1] }));
  const find = (n) => hdrs.find((h) => h.name.toLowerCase() === String(n).toLowerCase());
  const request = {
    getUrl: () => rq.url, setUrl: (u) => { rq.url = String(u); },
    getMethod: () => rq.method, setMethod: (m) => { rq.method = String(m).toUpperCase(); },
    getHeader: (n) => { const h = find(n); return h ? h.value : null; },
    getHeaders: () => hdrs.map((h) => ({ name: h.name, value: h.value })),
    hasHeader: (n) => !!find(n),
    setHeader: (n, v) => { const h = find(n); if (h) h.value = String(v); else hdrs.push({ name: n, value: String(v) }); },
    addHeader: (n, v) => { hdrs.push({ name: n, value: String(v) }); },
    removeHeader: (n) => { for (let i = hdrs.length - 1; i >= 0; i--) if (hdrs[i].name.toLowerCase() === String(n).toLowerCase()) hdrs.splice(i, 1); },
    getBody: () => ({ text: rq.body, mimeType: (find('content-type') || {}).value || '' }),
    setBody: (b) => { rq.body = typeof b === 'string' ? b : (b && b.text) || ''; },
    getEnvironmentVariable: (k) => env[k], getEnvironment: () => Object.assign({}, env),
    setEnvironmentVariable: (k, v) => { env[k] = v; },
  };
  let response = null;
  if (input.response) {
    const r = input.response;
    response = {
      getStatusCode: () => r.code, getStatusMessage: () => r.status, getTime: () => r.time, getBytesRead: () => r.size,
      getHeader: (n) => { const h = r.headers.find((h) => h[0].toLowerCase() === String(n).toLowerCase()); return h ? h[1] : null; },
      getHeaders: () => r.headers.map((h) => ({ name: h[0], value: h[1] })),
      getBody: () => r.body,
    };
  }
  const store = { _d: {}, getItem(k) { return Promise.resolve(this._d[k] === undefined ? null : this._d[k]); }, setItem(k, v) { this._d[k] = v; return Promise.resolve(); }, hasItem(k) { return Promise.resolve(k in this._d); }, removeItem(k) { delete this._d[k]; return Promise.resolve(); } };
  const app = { alert: (t, m) => { logs.push('alert: ' + t + (m ? ' ' + m : '')); return Promise.resolve(); }, prompt: () => Promise.resolve(null), getPath: () => '', showSaveDialog: () => Promise.resolve({ canceled: true }) };

  const plugins = [];
  for (const [name, code] of sources) {
    try {
      const module = { exports: {} };
      const require = (m) => { throw new Error('require("' + m + '") is not available in insomnia-rs plugins'); };
      new Function('module', 'exports', 'require', 'console', code)(module, module.exports, require, console);
      plugins.push({ name, exp: module.exports || {} });
    } catch (e) { logs.push('plugin ' + name + ' failed to load: ' + (e && e.message ? e.message : e)); }
  }
  const asArray = (x) => (Array.isArray(x) ? x : x ? [x] : []);
  const state = { found: false, result: null, error: null };
  const guard = (name, fn) => { try { return fn(); } catch (e) { logs.push('plugin ' + name + ': ' + (e && e.message ? e.message : e)); } };

  if (input.phase === 'request') {
    const ctx = { request, store, app };
    for (const p of plugins) for (const h of asArray(p.exp.requestHooks)) guard(p.name, () => { const r = h(ctx); if (r && r.catch) r.catch((e) => logs.push('plugin ' + p.name + ': ' + e)); });
  } else if (input.phase === 'response') {
    const ctx = { request, response, store, app };
    for (const p of plugins) for (const h of asArray(p.exp.responseHooks)) guard(p.name, () => { const r = h(ctx); if (r && r.catch) r.catch((e) => logs.push('plugin ' + p.name + ': ' + e)); });
  } else if (input.phase === 'tag') {
    const ctx = { renderPurpose: 'send', context: Object.assign({}, env), meta: {}, store, app, util: { models: {} } };
    outer: for (const p of plugins) for (const t of asArray(p.exp.templateTags)) {
      if (t && t.name === input.tag.name && typeof t.run === 'function') {
        state.found = true;
        try {
          const r = t.run(ctx, ...input.tag.args);
          if (r && typeof r.then === 'function') r.then((v) => { state.result = v === undefined || v === null ? '' : String(v); }, (e) => { state.error = String((e && e.message) || e); });
          else state.result = r === undefined || r === null ? '' : String(r);
        } catch (e) { state.error = String((e && e.message) || e); }
        break outer;
      }
    }
  }
  globalThis.__finish = () => JSON.stringify({
    request: { url: rq.url, method: rq.method, headers: hdrs.map((h) => [h.name, h.value]), body: rq.body },
    env, logs, found: state.found, result: state.result, error: state.error,
  });
})();
"#;

fn run(phase: &str, plugins: &[(String, String)], mut input: Value) -> PluginOut {
    input["phase"] = json!(phase);
    let sources = Value::Array(plugins.iter().map(|(n, c)| json!([n, c])).collect());
    let src = PRELUDE
        .replace("__INPUT__", &js_string(&input.to_string()))
        .replace("__SOURCES__", &js_string(&sources.to_string()));
    let fallback = input.clone();
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || {
            let mut ctx = Context::default();
            ctx.runtime_limits_mut().set_loop_iteration_limit(2_000_000);
            ctx.runtime_limits_mut().set_recursion_limit(256);
            let prelude = ctx.eval(Source::from_bytes(src.as_bytes())).map(|_| ());
            let _ = ctx.run_jobs();
            let finished = prelude.and_then(|()| ctx.eval(Source::from_bytes("__finish()")));
            finish(finished.map(|v| v.as_string().map(|s| s.to_std_string_escaped()).unwrap_or_default()))
        })
        .ok()
        .and_then(|h| h.join().ok())
        .unwrap_or_else(|| crashed(&fallback))
}

/// Turn the engine's final output, or the error that stopped it, into a plugin result.
fn finish<E: std::fmt::Display>(text: Result<String, E>) -> PluginOut {
    match text {
        Ok(s) => from_output(&s),
        Err(e) => PluginOut {
            error: Some(format!("{e}")),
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
        let out = finish::<String>(Err("boom".into()));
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
        let Some(j) = rest[i..].find("%}") else { break };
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
            ("req.js".into(), "require('fs')".into()),
            (
                "ok.js".into(),
                "module.exports.requestHooks = [(c) => c.request.setHeader('A','1')];".into(),
            ),
        ];
        let o = request_hooks(&p, request_json("u", "GET", &[], ""), json!({}));
        assert_eq!(o.request["headers"][0][0], "A");
        assert!(o.logs.iter().any(|l| l.contains("bad.js failed to load")));
        assert!(o.logs.iter().any(|l| l.contains("require(\"fs\") is not available")));
    }
}
