//! Pre-request / after-response scripting. Scripts run in an embedded JS engine (boa) against an
//! `insomnia` object that mirrors the common parts of Insomnia's scripting API.
use boa_engine::{Context, Source};
use serde_json::{Value, json};
use std::sync::mpsc::RecvTimeoutError;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ScriptOut {
    pub request: Value,
    pub env: Value,
    pub logs: Vec<String>,
    /// (name, passed, failure message)
    pub tests: Vec<(String, bool, String)>,
    pub error: Option<String>,
}

const PRELUDE: &str = r#"
(function () {
  const input = JSON.parse(__INPUT__);
  const logs = [];
  const tests = [];
  const fmt = (v) => { try { return typeof v === 'string' ? v : JSON.stringify(v); } catch (e) { return String(v); } };
  const console = { log: (...a) => logs.push(a.map(fmt).join(' ')), info: (...a) => logs.push(a.map(fmt).join(' ')), warn: (...a) => logs.push('warn: ' + a.map(fmt).join(' ')), error: (...a) => logs.push('error: ' + a.map(fmt).join(' ')) };

  const env = input.environment || {};
  const environment = {
    get: (k) => env[k], set: (k, v) => { env[k] = v; }, unset: (k) => { delete env[k]; },
    has: (k) => k in env, toObject: () => Object.assign({}, env), clear: () => { for (const k in env) delete env[k]; },
  };

  const rq = input.request || { url: '', method: 'GET', headers: [], body: '' };
  const hdrs = rq.headers.map((h) => ({ key: h[0], value: h[1] }));
  const headers = {
    get: (n) => { const h = hdrs.find((h) => h.key.toLowerCase() === String(n).toLowerCase()); return h ? h.value : undefined; },
    has: (n) => hdrs.some((h) => h.key.toLowerCase() === String(n).toLowerCase()),
    add: (h) => hdrs.push({ key: h.key, value: String(h.value) }),
    upsert: (h) => { const x = hdrs.find((y) => y.key.toLowerCase() === h.key.toLowerCase()); if (x) x.value = String(h.value); else hdrs.push({ key: h.key, value: String(h.value) }); },
    remove: (n) => { for (let i = hdrs.length - 1; i >= 0; i--) if (hdrs[i].key.toLowerCase() === String(n).toLowerCase()) hdrs.splice(i, 1); },
    all: () => hdrs.map((h) => ({ key: h.key, value: h.value })),
    toObject: () => hdrs.reduce((o, h) => { o[h.key] = h.value; return o; }, {}),
  };
  const request = { url: rq.url, method: rq.method, headers, body: { mode: 'raw', raw: rq.body, text: () => request.body.raw } };

  let response;
  if (input.response) {
    const r = input.response;
    response = {
      code: r.code, status: r.status, responseTime: r.time, size: r.size,
      headers: { get: (n) => { const h = r.headers.find((h) => h[0].toLowerCase() === String(n).toLowerCase()); return h ? h[1] : undefined; }, has: (n) => r.headers.some((h) => h[0].toLowerCase() === String(n).toLowerCase()), all: () => r.headers.map((h) => ({ key: h[0], value: h[1] })), toObject: () => r.headers.reduce((o, h) => { o[h[0]] = h[1]; return o; }, {}) },
      text: () => r.body, json: () => JSON.parse(r.body),
      to: { have: { status: (c) => { if (r.code !== c) throw new Error('expected response to have status ' + c + ' but got ' + r.code); } } },
    };
  }

  // ---- chai-style expect ----
  const typeOf = (v) => (v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v);
  const deepEq = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const expect = (val) => {
    const mk = (neg) => {
      const o = {};
      ['to', 'be', 'been', 'is', 'that', 'which', 'and', 'has', 'have', 'with', 'at', 'of', 'same', 'does', 'deep', 'a_', 'an_'].forEach((k) => Object.defineProperty(o, k, { get: () => o }));
      Object.defineProperty(o, 'not', { get: () => mk(!neg) });
      const check = (cond, msg, nmsg) => { if (neg ? cond : !cond) throw new Error(neg ? nmsg : msg); };
      const prop = (name, fn) => Object.defineProperty(o, name, { get: () => { fn(); return o; } });
      prop('ok', () => check(!!val, 'expected ' + fmt(val) + ' to be truthy', 'expected ' + fmt(val) + ' to be falsy'));
      prop('true', () => check(val === true, 'expected ' + fmt(val) + ' to be true', 'expected value not to be true'));
      prop('false', () => check(val === false, 'expected ' + fmt(val) + ' to be false', 'expected value not to be false'));
      prop('null', () => check(val === null, 'expected ' + fmt(val) + ' to be null', 'expected value not to be null'));
      prop('undefined', () => check(val === undefined, 'expected ' + fmt(val) + ' to be undefined', 'expected value not to be undefined'));
      prop('exist', () => check(val !== null && val !== undefined, 'expected value to exist', 'expected value not to exist'));
      prop('empty', () => check((typeof val === 'object' && val !== null ? Object.keys(val).length : (val || '').length) === 0, 'expected ' + fmt(val) + ' to be empty', 'expected value not to be empty'));
      const eq = (x) => check(val === x, 'expected ' + fmt(val) + ' to equal ' + fmt(x), 'expected ' + fmt(val) + ' not to equal ' + fmt(x));
      const eql = (x) => check(deepEq(val, x), 'expected ' + fmt(val) + ' to deeply equal ' + fmt(x), 'expected ' + fmt(val) + ' not to deeply equal ' + fmt(x));
      o.equal = eq; o.equals = eq; o.eq = eq; o.eql = eql; o.eqls = eql;
      o.above = (n) => check(val > n, 'expected ' + fmt(val) + ' to be above ' + n, 'expected ' + fmt(val) + ' not to be above ' + n);
      o.greaterThan = o.above; o.gt = o.above;
      o.below = (n) => check(val < n, 'expected ' + fmt(val) + ' to be below ' + n, 'expected ' + fmt(val) + ' not to be below ' + n);
      o.lessThan = o.below; o.lt = o.below;
      o.least = (n) => check(val >= n, 'expected ' + fmt(val) + ' to be at least ' + n, 'expected ' + fmt(val) + ' to be below ' + n);
      o.most = (n) => check(val <= n, 'expected ' + fmt(val) + ' to be at most ' + n, 'expected ' + fmt(val) + ' to be above ' + n);
      o.a = (t) => check(typeOf(val) === t, 'expected ' + fmt(val) + ' to be a ' + t, 'expected ' + fmt(val) + ' not to be a ' + t);
      o.an = o.a;
      o.include = (x) => check(typeof val === 'string' ? val.includes(x) : Array.isArray(val) ? val.some((v) => deepEq(v, x)) : (val !== null && typeof val === 'object' && x in val), 'expected ' + fmt(val) + ' to include ' + fmt(x), 'expected ' + fmt(val) + ' not to include ' + fmt(x));
      o.includes = o.include; o.contain = o.include; o.contains = o.include;
      o.property = (n, v) => check(val !== null && val !== undefined && n in Object(val) && (v === undefined || deepEq(val[n], v)), 'expected ' + fmt(val) + ' to have property ' + n + (v === undefined ? '' : ' of ' + fmt(v)), 'expected ' + fmt(val) + ' not to have property ' + n);
      o.lengthOf = (n) => check(val.length === n, 'expected length ' + val.length + ' to be ' + n, 'expected length not to be ' + n);
      o.length = o.lengthOf;
      o.match = (re) => check(re.test(val), 'expected ' + fmt(val) + ' to match ' + re, 'expected ' + fmt(val) + ' not to match ' + re);
      o.oneOf = (arr) => check(arr.some((x) => deepEq(x, val)), 'expected ' + fmt(val) + ' to be one of ' + fmt(arr), 'expected ' + fmt(val) + ' not to be one of ' + fmt(arr));
      o.status = (c) => check(val && (val.code === c), 'expected response to have status ' + c, 'expected response not to have status ' + c);
      return o;
    };
    return mk(false);
  };

  const insomnia = {
    environment, variables: environment, collectionVariables: environment, globals: environment, baseEnvironment: environment,
    request, response, expect,
    test: (name, fn) => { try { fn(); tests.push([name, true, '']); } catch (e) { tests.push([name, false, String((e && e.message) || e)]); } },
    info: { eventName: input.response ? 'afterResponse' : 'prerequest' },
  };
  const result = { error: null };
  try {
    // The same object under three names: Insomnia's and Postman's, so their scripts run unchanged, and `api`.
    const f = new Function('insomnia', 'pm', 'api', 'console', 'expect', __CODE__);
    f(insomnia, insomnia, insomnia, console, expect);
  } catch (e) { result.error = String((e && e.stack && !String(e.message) ? e.stack : (e && e.name ? e.name + ': ' : '') + (e && e.message ? e.message : e))); }
  result.request = { url: request.url, method: request.method, headers: hdrs.map((h) => [h.key, h.value]), body: request.body.raw };
  result.env = env; result.logs = logs; result.tests = tests;
  return JSON.stringify(result);
})()
"#;

/// Wall-clock budget for one script run. The iteration limit in `run_inner` still bounds the CPU a
/// timed-out script can burn after we stop waiting for it.
pub const SCRIPT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Runs a script on its own large-stack thread: boa's parser/interpreter recurse deeply (especially in
/// debug builds) and would overflow the UI or executor thread stacks.
pub fn run(code: &str, input: &Value) -> ScriptOut {
    run_with_timeout(code, input, SCRIPT_TIMEOUT)
}

fn run_with_timeout(code: &str, input: &Value, limit: std::time::Duration) -> ScriptOut {
    if code.trim().is_empty() {
        return run_inner(code, input);
    }
    let job = crate::sandbox::Job::Script {
        code: code.to_string(),
        input: input.clone(),
    };
    from_worker(crate::sandbox::run(&job, limit), code, input, limit)
}

/// A script result from what its worker did; with no worker, the script runs on a thread instead.
fn from_worker(outcome_: crate::sandbox::Outcome, code: &str, input: &Value, limit: std::time::Duration) -> ScriptOut {
    match outcome_ {
        crate::sandbox::Outcome::Done(out) => serde_json::from_str(&out).unwrap_or_else(|e| ScriptOut {
            error: Some(format!("script result unreadable: {e}")),
            ..Default::default()
        }),
        crate::sandbox::Outcome::TimedOut => ScriptOut {
            error: Some(format!(
                "script timed out after {} s and was stopped",
                limit.as_secs_f32()
            )),
            ..Default::default()
        },
        crate::sandbox::Outcome::Crashed => outcome(Err(RecvTimeoutError::Disconnected), limit),
        crate::sandbox::Outcome::Unavailable => run_on_thread(code, input, limit),
    }
}

/// Run a script on a thread of this process, for when no worker process can be started. A script that never
/// ends keeps its thread busy until the engine's loop limit stops it.
fn run_on_thread(code: &str, input: &Value, limit: std::time::Duration) -> ScriptOut {
    let (code, input) = (code.to_string(), input.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    // A failed spawn drops the sender, which reads as a crashed worker.
    let spawned = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || {
            // The receiver may have given up already; that's fine.
            let _ = tx.send(run_inner(&code, &input));
        });
    let received = spawned.map_or(Err(RecvTimeoutError::Disconnected), |_| rx.recv_timeout(limit));
    outcome(received, limit)
}

/// Turn what the worker thread delivered into a script result.
fn outcome(received: Result<ScriptOut, RecvTimeoutError>, limit: std::time::Duration) -> ScriptOut {
    match received {
        Ok(out) => out,
        Err(RecvTimeoutError::Timeout) => ScriptOut {
            error: Some(format!("script timed out after {} s", limit.as_secs_f32())),
            ..Default::default()
        },
        // The worker panicked or never started, so it sent nothing.
        Err(RecvTimeoutError::Disconnected) => ScriptOut {
            error: Some("script engine crashed".into()),
            ..Default::default()
        },
    }
}

pub(crate) fn run_inner(code: &str, input: &Value) -> ScriptOut {
    if code.trim().is_empty() {
        return ScriptOut {
            request: input["request"].clone(),
            env: input["environment"].clone(),
            ..Default::default()
        };
    }
    let src = PRELUDE
        .replace(
            "__INPUT__",
            &serde_json::to_string(&input.to_string()).unwrap_or_else(|_| "\"{}\"".into()),
        )
        .replace(
            "__CODE__",
            &serde_json::to_string(code).unwrap_or_else(|_| "\"\"".into()),
        );
    let mut ctx = Context::default();
    ctx.runtime_limits_mut().set_loop_iteration_limit(2_000_000);
    ctx.runtime_limits_mut().set_recursion_limit(256);
    match ctx.eval(Source::from_bytes(src.as_bytes())) {
        Ok(v) => from_output(&v.as_string().map(|s| s.to_std_string_escaped()).unwrap_or_default()),
        Err(e) => ScriptOut {
            error: Some(format!("{e}")),
            request: input["request"].clone(),
            env: input["environment"].clone(),
            ..Default::default()
        },
    }
}

/// Read the JSON the prelude produced.
fn from_output(text: &str) -> ScriptOut {
    match serde_json::from_str::<Value>(text) {
        Ok(o) => ScriptOut {
            request: o["request"].clone(),
            env: o["env"].clone(),
            logs: o["logs"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            tests: o["tests"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|t| {
                            (
                                t[0].as_str().unwrap_or("").to_string(),
                                t[1].as_bool().unwrap_or(false),
                                t[2].as_str().unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
            error: o["error"].as_str().map(String::from),
        },
        Err(e) => ScriptOut {
            error: Some(format!("script result unreadable: {e}")),
            ..Default::default()
        },
    }
}

/// Request snapshot handed to scripts.
pub fn request_json(url: &str, method: &str, headers: &[(String, String)], body: &str) -> Value {
    json!({ "url": url, "method": method, "headers": headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(), "body": body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_request_mutates_request_and_env() {
        let input = json!({"request": request_json("http://a/x", "GET", &[("A".into(), "1".into())], ""), "environment": {"tok": "t"}});
        let out = run(
            "insomnia.request.url += '?q=' + insomnia.environment.get('tok'); insomnia.request.headers.add({key:'X', value:'y'}); insomnia.environment.set('n', 5); console.log('hi', {a:1});",
            &input,
        );
        assert_eq!(out.error, None);
        assert_eq!(out.request["url"], "http://a/x?q=t");
        assert_eq!(out.request["headers"][1][0], "X");
        assert_eq!(out.env["n"], 5);
        assert_eq!(out.logs[0], "hi {\"a\":1}");
    }

    #[test]
    fn the_script_object_answers_to_insomnia_pm_and_api() {
        let input = json!({"request": request_json("u", "GET", &[], ""), "environment": {}});
        let out = run(
            "insomnia.environment.set('a', 1); pm.environment.set('b', 2); api.environment.set('c', api === pm && pm === insomnia);",
            &input,
        );
        assert_eq!(out.error, None);
        assert_eq!(
            (out.env["a"].clone(), out.env["b"].clone(), out.env["c"].clone()),
            (json!(1), json!(2), json!(true))
        );
    }

    #[test]
    fn tests_and_expect() {
        let input = json!({"request": request_json("u", "GET", &[], ""), "environment": {}, "response": {"code": 200, "status": "OK", "time": 12, "size": 9, "headers": [["Content-Type","application/json"]], "body": "{\"a\":[1,2]}"}});
        let out = run(
            "insomnia.test('status', () => insomnia.expect(insomnia.response.code).to.equal(200)); \
             insomnia.test('body', () => { const j = insomnia.response.json(); insomnia.expect(j.a).to.have.lengthOf(2); insomnia.expect(j).to.have.property('a'); }); \
             insomnia.test('fails', () => insomnia.expect(1).to.equal(2)); \
             insomnia.test('not', () => insomnia.expect('abc').to.not.include('z'));",
            &input,
        );
        assert_eq!(out.error, None);
        assert_eq!(out.tests.len(), 4);
        assert!(out.tests[0].1 && out.tests[1].1 && out.tests[3].1);
        assert!(!out.tests[2].1);
        assert!(out.tests[2].2.contains("to equal 2"));
    }

    #[test]
    fn errors_and_runaway_loops_are_contained() {
        let input = json!({"request": request_json("u", "GET", &[], ""), "environment": {}});
        assert!(run("throw new Error('boom')", &input).error.unwrap().contains("boom"));
        assert!(run("let x = ;", &input).error.is_some());
        assert!(run("while(true){}", &input).error.is_some());
    }

    #[test]
    fn unbounded_recursion_is_contained() {
        let input = json!({"request": request_json("u", "GET", &[], ""), "environment": {}});
        let out = run("function f(n) { return f(n + 1); } f(0);", &input);
        assert!(out.error.is_some(), "recursion must stop with an error");
    }

    #[test]
    fn runaway_loop_stops_within_a_few_seconds() {
        let input = json!({"request": request_json("u", "GET", &[], ""), "environment": {}});
        let started = std::time::Instant::now();
        let out = run("let n = 0; while (true) { n++; }", &input);
        assert!(out.error.is_some());
        // The loop limit ends it; slow CI machines need a generous bound.
        assert!(
            started.elapsed() < std::time::Duration::from_secs(40),
            "took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn wall_clock_limit_returns_an_error_without_waiting_for_the_script() {
        let input = json!({"request": request_json("u", "GET", &[], ""), "environment": {}});
        let started = std::time::Instant::now();
        let out = run_with_timeout(
            "let n = 0; while (true) { n++; }",
            &input,
            std::time::Duration::from_millis(200),
        );
        assert!(out.error.unwrap_or_default().contains("timed out"));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn empty_script_passes_the_request_and_environment_through() {
        let input = json!({"request": {"url": "https://a.io"}, "environment": {"k": 1}});
        let out = run("   ", &input);
        assert_eq!(out.request["url"], "https://a.io");
        assert_eq!(out.env["k"], 1);
        assert!(out.error.is_none());
    }

    #[test]
    fn a_worker_that_sent_nothing_reads_as_crashed() {
        let out = outcome(Err(RecvTimeoutError::Disconnected), Duration::from_secs(1));
        assert_eq!(out.error.as_deref(), Some("script engine crashed"));
    }

    #[test]
    fn each_worker_outcome_becomes_a_script_result() {
        use crate::sandbox::Outcome;
        let input = json!({"request": request_json("http://a", "GET", &[], ""), "environment": {}});
        let limit = Duration::from_secs(2);
        let done = from_worker(
            Outcome::Done(r#"{"request":{},"env":{"k":1},"logs":["hi"],"tests":[],"error":null}"#.into()),
            "x",
            &input,
            limit,
        );
        assert_eq!((done.env["k"].clone(), done.logs), (json!(1), vec!["hi".to_string()]));
        let bad = from_worker(Outcome::Done("nope".into()), "x", &input, limit);
        assert!(bad.error.unwrap().starts_with("script result unreadable"));
        let stopped = from_worker(Outcome::TimedOut, "x", &input, limit);
        assert_eq!(
            stopped.error.as_deref(),
            Some("script timed out after 2 s and was stopped")
        );
        let crashed = from_worker(Outcome::Crashed, "x", &input, limit);
        assert_eq!(crashed.error.as_deref(), Some("script engine crashed"));
        let here = from_worker(Outcome::Unavailable, "insomnia.environment.set('t', 3);", &input, limit);
        assert_eq!(here.env["t"], 3, "with no worker the script runs on a thread");
    }

    #[test]
    fn a_worker_that_runs_too_long_reads_as_timed_out() {
        let out = outcome(Err(RecvTimeoutError::Timeout), Duration::from_millis(1500));
        assert_eq!(out.error.as_deref(), Some("script timed out after 1.5 s"));
    }

    #[test]
    fn unreadable_prelude_output_is_reported() {
        let out = from_output("not json");
        assert!(out.error.is_some_and(|e| e.starts_with("script result unreadable")));
    }

    #[test]
    fn prelude_output_fills_every_field() {
        let out = from_output(
            r#"{"request":{"url":"u"},"env":{"k":2},"logs":["a",3],"tests":[["t",true,""],["u",false,"boom"]],"error":"bad"}"#,
        );
        assert_eq!(out.request["url"], "u");
        assert_eq!(out.env["k"], 2);
        assert_eq!(out.logs, vec!["a".to_string()]);
        assert_eq!(out.tests.len(), 2);
        assert_eq!(out.tests[1], ("u".to_string(), false, "boom".to_string()));
        assert_eq!(out.error.as_deref(), Some("bad"));
    }

    #[test]
    fn prelude_output_without_lists_defaults_them() {
        let out = from_output(r#"{"logs":"nope","tests":{}}"#);
        assert!(out.logs.is_empty());
        assert!(out.tests.is_empty());
    }
}

#[cfg(test)]
mod sandbox_tests;
