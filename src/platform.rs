//! Everything the app asks of the operating system: running programs, opening files and URLs.
//! `System` does the real work. Code that needs these calls takes a `Host`, so tests can record
//! the calls with `testing::Recorder` instead of launching git or a browser.
use std::io;
use std::path::Path;

/// What a program printed and whether it exited successfully.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait Host: Send + Sync + std::fmt::Debug {
    /// Run `program` with `args` in `dir` and collect its output. `Err` means it could not be started.
    fn run(&self, program: &str, args: &[&str], dir: &Path) -> io::Result<Output>;
    /// [`Host::run`] with extra environment variables and, when given, text written to the program's input.
    /// The default ignores both, which suits recorders.
    fn run_with(
        &self,
        program: &str,
        args: &[&str],
        dir: &Path,
        env: &[(&str, &str)],
        stdin: Option<&str>,
    ) -> io::Result<Output> {
        let _ = (env, stdin);
        self.run(program, args, dir)
    }
    /// Open a file or folder with the system's default application, without waiting for it.
    fn open(&self, path: &Path) -> io::Result<()>;
    /// Launch the system browser at `url`, without waiting for it.
    fn browse(&self, url: &str) -> io::Result<()>;
}

/// The real operating system.
#[derive(Debug, Default, Clone, Copy)]
pub struct System;

/// The command that opens files and URLs on this platform, and any argument it needs before them.
#[cfg(target_os = "macos")]
const OPENER: (&str, &[&str]) = ("open", &[]);
#[cfg(windows)]
const OPENER: (&str, &[&str]) = ("rundll32", &["url.dll,FileProtocolHandler"]);
#[cfg(not(any(target_os = "macos", windows)))]
const OPENER: (&str, &[&str]) = ("xdg-open", &[]);

/// A command that, on Windows, does not flash a console window when the app (a window program) runs it.
fn command(program: &str) -> std::process::Command {
    #[cfg_attr(not(windows), allow(unused_mut, reason = "changed only on Windows"))]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Start `program` with one argument and leave it running.
fn launch((program, first): (&str, &[&str]), arg: &std::ffi::OsStr) -> io::Result<()> {
    command(program).args(first).arg(arg).spawn().map(|_| ())
}

impl Host for System {
    fn run(&self, program: &str, args: &[&str], dir: &Path) -> io::Result<Output> {
        self.run_with(program, args, dir, &[], None)
    }

    fn run_with(
        &self,
        program: &str,
        args: &[&str],
        dir: &Path,
        env: &[(&str, &str)],
        stdin: Option<&str>,
    ) -> io::Result<Output> {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = command(program)
            .args(args)
            .current_dir(dir)
            .envs(env.iter().copied())
            .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
            pipe.write_all(text.as_bytes())?;
        }
        let out = child.wait_with_output()?;
        Ok(Output {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    fn open(&self, path: &Path) -> io::Result<()> {
        launch(OPENER, path.as_os_str())
    }

    fn browse(&self, url: &str) -> io::Result<()> {
        launch(OPENER, url.as_ref())
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use std::sync::Mutex;

    /// Records the calls the app makes instead of making them. Every call succeeds.
    #[derive(Debug, Default)]
    pub struct Recorder {
        pub calls: Mutex<Vec<String>>,
        /// Make `browse` fail, as when no browser can be launched.
        pub fail_browse: bool,
        /// Make `run` fail, as when the program cannot be started.
        pub fail_run: bool,
    }

    impl Recorder {
        pub fn calls(&self) -> Vec<String> {
            self.calls.lock().map(|c| c.clone()).unwrap_or_default()
        }
    }

    impl Host for Recorder {
        fn run(&self, program: &str, args: &[&str], dir: &Path) -> io::Result<Output> {
            let line = format!("run {program} {} in {}", args.join(" "), dir.display());
            self.calls.lock().map(|mut c| c.push(line)).ok();
            if self.fail_run {
                return Err(io::Error::other("not found"));
            }
            Ok(Output {
                success: true,
                ..Default::default()
            })
        }

        fn open(&self, path: &Path) -> io::Result<()> {
            self.calls
                .lock()
                .map(|mut c| c.push(format!("open {}", path.display())))
                .ok();
            Ok(())
        }

        fn browse(&self, url: &str) -> io::Result<()> {
            if self.fail_browse {
                return Err(io::Error::other("no browser"));
            }
            self.calls.lock().map(|mut c| c.push(format!("browse {url}"))).ok();
            Ok(())
        }
    }

    #[test]
    fn recorder_keeps_the_calls_in_order() {
        let r = Recorder::default();
        r.open(Path::new("/tmp/x")).unwrap();
        r.browse("https://a.io").unwrap();
        let out = r.run("git", &["status"], Path::new("/repo")).unwrap();
        assert!(out.success);
        assert_eq!(
            r.calls(),
            ["open /tmp/x", "browse https://a.io", "run git status in /repo"]
        );
    }

    #[test]
    fn system_runs_a_program_and_reports_its_exit_status() {
        let exe = std::env::current_exe().unwrap();
        let out = System.run(exe.to_str().unwrap(), &["--list"], Path::new(".")).unwrap();
        assert!(out.success);
        assert!(out.stdout.contains("system_runs_a_program"));
        let missing = System.run("/definitely/not/a/program", &[], Path::new("."));
        assert!(missing.is_err());
    }

    #[test]
    fn launching_runs_a_program_without_waiting_for_it() {
        assert!(launch(("true", &[]), std::ffi::OsStr::new("x")).is_ok());
        assert!(launch(("/definitely/not/a/program", &[]), std::ffi::OsStr::new("x")).is_err());
    }
}
