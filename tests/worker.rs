//! Scripts run in a worker process started from the app's own executable, and a script that never ends is
//! stopped when its time is up instead of running on in the background.
#![allow(clippy::panic, clippy::unwrap_used)]

use insomnia_rs::sandbox::{Job, Outcome, run_in};
use serde_json::json;
use std::path::Path;
use std::time::{Duration, Instant};

fn exe() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_insomnia-rs"))
}

fn input() -> serde_json::Value {
    json!({"request": {"url": "http://a", "method": "GET", "headers": [], "body": ""}, "environment": {}})
}

#[test]
fn a_script_runs_in_the_worker_and_its_result_comes_back() {
    let job = Job::Script {
        code: "insomnia.environment.set('answer', 6 * 7); console.log('from the worker');".into(),
        input: input(),
    };
    let Outcome::Done(out) = run_in(exe(), &job, Duration::from_secs(30)) else {
        panic!("the worker answers");
    };
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["env"]["answer"], 42);
    assert_eq!(v["logs"][0], "from the worker");
}

#[test]
fn a_script_that_never_ends_is_stopped_when_its_time_is_up() {
    // Each call's loop stays under the engine's loop limit, and the outer loop allows millions of calls, so
    // only stopping the worker ends this.
    let job = Job::Script {
        code: "function spin() { let i = 0; while (i < 1000000) i++; } while (true) spin();".into(),
        input: input(),
    };
    let started = Instant::now();
    assert_eq!(run_in(exe(), &job, Duration::from_secs(2)), Outcome::TimedOut);
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "stopped promptly: {:?}",
        started.elapsed()
    );
}

#[test]
fn a_plugin_runs_in_the_worker() {
    let job = Job::Plugin {
        phase: "request".into(),
        plugins: vec![(
            "p.js".into(),
            "module.exports.requestHooks = [(c) => c.request.setHeader('X-From', 'worker')];".into(),
        )],
        input: input(),
        root: std::env::temp_dir(),
    };
    let Outcome::Done(out) = run_in(exe(), &job, Duration::from_secs(30)) else {
        panic!("the worker answers");
    };
    assert!(out.contains("X-From"), "{out}");
}
