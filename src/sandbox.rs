//! Scripts and plugins run in a worker process: the app starts its own executable with [`WORKER_FLAG`], writes one
//! job to its input and reads the result from its output. When the time limit passes the worker is killed, so a
//! script that never ends stops at once instead of spinning on a thread until the engine's loop limit, which does
//! not bound a loop that calls a function that loops. Where no worker can be started the job runs on a thread of
//! this process, as before.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

/// The first argument that makes the app's executable a worker.
pub const WORKER_FLAG: &str = "--script-worker";

/// One piece of work for a worker.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Job {
    /// A pre- or after-response script.
    Script { code: String, input: Value },
    /// Plugin hooks or a template tag, with the plugins folder `fs` may read.
    Plugin {
        phase: String,
        plugins: Vec<(String, String)>,
        input: Value,
        root: PathBuf,
    },
}

impl Job {
    /// Do the job here, returning its result as JSON.
    pub fn run_here(self) -> String {
        match self {
            Job::Script { code, input } => {
                serde_json::to_string(&crate::script::run_inner(&code, &input)).unwrap_or_default()
            }
            Job::Plugin {
                phase,
                plugins,
                input,
                root,
            } => serde_json::to_string(&crate::plugins::run_inner(&phase, &plugins, input, &root)).unwrap_or_default(),
        }
    }
}

/// The worker's whole life: read a job, do it, write the result. Returns the process exit code.
pub fn worker_main(input: &mut impl Read, output: &mut impl Write) -> i32 {
    let mut text = String::new();
    if input.read_to_string(&mut text).is_err() {
        return 2;
    }
    let Ok(job) = serde_json::from_str::<Job>(&text) else {
        return 2;
    };
    // The engine recurses deeply, so the work runs on a thread with a large stack, as in the app.
    let done = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || job.run_here())
        .ok()
        .and_then(|h| h.join().ok());
    match done {
        Some(out) if output.write_all(out.as_bytes()).is_ok() => 0,
        _ => 3,
    }
}

/// The executable to start workers from: the app itself, or under test the one a test names.
fn worker_exe() -> Option<PathBuf> {
    if cfg!(test) {
        std::env::var_os("RUSTOMNIA_SCRIPT_WORKER").map(PathBuf::from)
    } else {
        std::env::current_exe().ok()
    }
}

/// What came of a job run in a worker.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The worker's result, as JSON.
    Done(String),
    /// The worker ran past `limit` and was killed.
    TimedOut,
    /// The worker exited without a result.
    Crashed,
    /// No worker could be started; run the job another way.
    Unavailable,
}

/// Run `job` in a worker started from `exe`, killing it after `limit`.
pub fn run_in(exe: &std::path::Path, job: &Job, limit: Duration) -> Outcome {
    use std::process::{Command, Stdio};
    let Ok(payload) = serde_json::to_vec(job) else {
        return Outcome::Unavailable;
    };
    let Ok(mut child) = Command::new(exe)
        .arg(WORKER_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Outcome::Unavailable;
    };
    if let Some(mut stdin) = child.stdin.take() {
        // A worker that exits early closes its input; the exit status says what happened.
        let _ = stdin.write_all(&payload);
    }
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        return Outcome::Crashed;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.read_to_string(&mut out);
        let _ = tx.send(out);
    });
    match rx.recv_timeout(limit) {
        Ok(out) => {
            let ok = child.wait().is_ok_and(|s| s.success());
            if ok && !out.is_empty() {
                Outcome::Done(out)
            } else {
                Outcome::Crashed
            }
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            Outcome::TimedOut
        }
    }
}

/// Run `job` in a worker when one can be started.
pub fn run(job: &Job, limit: Duration) -> Outcome {
    match worker_exe() {
        Some(exe) => run_in(&exe, job, limit),
        None => Outcome::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_worker_reads_a_job_and_writes_its_result() {
        let job = Job::Script {
            code: "insomnia.environment.set('n', 1 + 1);".into(),
            input: json!({"request": crate::script::request_json("http://a", "GET", &[], ""), "environment": {}}),
        };
        let mut out = vec![];
        assert_eq!(
            worker_main(&mut serde_json::to_vec(&job).unwrap().as_slice(), &mut out),
            0
        );
        let v: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["env"]["n"], 2);

        let plugin = Job::Plugin {
            phase: "request".into(),
            plugins: vec![(
                "p.js".into(),
                "module.exports.requestHooks = [(c) => c.request.setHeader('A', '1')];".into(),
            )],
            input: json!({"request": crate::script::request_json("http://a", "GET", &[], ""), "environment": {}}),
            root: std::env::temp_dir(),
        };
        let mut out = vec![];
        assert_eq!(
            worker_main(&mut serde_json::to_vec(&plugin).unwrap().as_slice(), &mut out),
            0
        );
        assert!(String::from_utf8(out).unwrap().contains("\"A\""));
    }

    #[test]
    fn a_worker_given_no_job_exits_with_an_error() {
        let mut out = vec![];
        assert_eq!(worker_main(&mut b"not a job".as_slice(), &mut out), 2);
        assert!(out.is_empty());
        assert_eq!(worker_main(&mut [0xff_u8, 0xfe].as_slice(), &mut out), 2);
    }

    #[test]
    fn without_a_worker_the_job_is_left_to_the_caller() {
        let job = Job::Script {
            code: String::new(),
            input: json!({}),
        };
        assert_eq!(run(&job, Duration::from_secs(1)), Outcome::Unavailable);
        assert_eq!(
            run_in(
                std::path::Path::new("/nonexistent/worker"),
                &job,
                Duration::from_secs(1)
            ),
            Outcome::Unavailable
        );
    }

    #[test]
    fn a_worker_that_cannot_write_its_result_fails() {
        let job = Job::Script {
            code: "1".into(),
            input: json!({"request": crate::script::request_json("http://a", "GET", &[], ""), "environment": {}}),
        };
        assert_eq!(
            worker_main(
                &mut serde_json::to_vec(&job).unwrap().as_slice(),
                &mut [0_u8; 0].as_mut_slice()
            ),
            3
        );
    }

    /// A stand-in worker: a shell script that does `body` in place of running the job.
    #[cfg(unix)]
    fn fake_worker(dir: &std::path::Path, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(format!("worker-{}", body.len()));
        std::fs::write(&path, format!("#!/bin/sh\ncat >/dev/null\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn what_a_worker_did_decides_the_outcome() {
        let dir = std::env::temp_dir().join(format!("rustomnia-fake-worker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let job = Job::Script {
            code: "1".into(),
            input: json!({}),
        };
        let limit = Duration::from_secs(5);
        let answered = fake_worker(&dir, "printf '{}'");
        assert_eq!(run_in(&answered, &job, limit), Outcome::Done("{}".into()));
        let silent = fake_worker(&dir, "exit 0");
        assert_eq!(run_in(&silent, &job, limit), Outcome::Crashed);
        let failed = fake_worker(&dir, "printf 'half'; exit 3");
        assert_eq!(run_in(&failed, &job, limit), Outcome::Crashed);
        let stuck = fake_worker(&dir, "exec sleep 30");
        let started = std::time::Instant::now();
        assert_eq!(run_in(&stuck, &job, Duration::from_millis(300)), Outcome::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(10));
        crate::test_util::remove_tree(&dir);
    }
}
