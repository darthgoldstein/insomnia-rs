//! Git sync for one collection: the collection is stored as `<repo>/<name>.rustomnia.json` and moved with the
//! system `git`. Every operation runs without prompts, so git never waits for a password nobody can type; a
//! login saved with [`Op::SaveLogin`] goes to git's credential helper, which on each platform is the system
//! keychain unless the repository already names a helper of its own.

use crate::io;
use crate::model::Workspace;
use crate::platform::Host;
use std::path::{Path, PathBuf};

/// One thing to do in the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Status,
    /// Write the collection and commit it with this message (empty for a default one).
    Commit(String),
    Pull,
    Push,
    /// Resolve every merge conflict with this side's version, then finish the merge.
    KeepMine,
    TakeTheirs,
    /// List the branches.
    Branches,
    /// Check out this branch (local, or a remote one such as `origin/x`) and load its copy of the collection.
    Switch(String),
    /// Make a branch here and check it out; the collection stays as it is.
    NewBranch(String),
    /// Compare the collection with its last committed version.
    Diff,
    /// Give git a user name and token for the `origin` remote's host.
    SaveLogin {
        user: String,
        token: String,
    },
}

/// The branches of a repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branches {
    pub current: String,
    pub local: Vec<String>,
    /// Remote branches with no local branch of the same name, such as `origin/feature`.
    pub remote: Vec<String>,
}

/// How the collection differs from its last commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Diff {
    /// One line per added, removed, renamed or changed request, folder or environment.
    pub summary: Vec<String>,
    /// The unified diff of the collection file.
    pub text: String,
}

/// What an operation did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The commands run and what they printed, followed by a plain-language note.
    pub log: String,
    /// A new copy of the collection to load, after a pull, a conflict resolution or a branch switch.
    pub collection: Option<String>,
    pub branches: Option<Branches>,
    pub diff: Option<Diff>,
}

/// Where the collection lives and how to reach git.
#[derive(Debug)]
pub struct Repo<'a> {
    pub host: &'a dyn Host,
    pub dir: PathBuf,
    /// The collection's file name in the repository.
    pub file: String,
    /// The credential helper to use when git has none configured: the system keychain's
    /// ([`keychain_helper`]), or `None` to add none.
    pub keychain: Option<String>,
}

/// The file a collection is stored in, in the repository at `dir`. A repository that builds before the rename
/// synced keeps its `<name>.insomnia.json` file.
pub fn file_name(dir: &Path, w: &Workspace) -> String {
    let name = w.name.replace(['/', '\\', ':'], "_");
    let old = format!("{name}.insomnia.json");
    let new = format!("{name}.rustomnia.json");
    if !dir.join(&new).exists() && dir.join(&old).exists() {
        old
    } else {
        new
    }
}

/// Where a collection is kept with Git Sync, for its dashboard card: the repository folder's name and the
/// branch checked out there. `None` unless `dir` is a git repository that holds this collection's file.
/// Reads `.git/HEAD` directly rather than running git, because the dashboard calls this on every draw.
pub fn linked(dir: &Path, w: &Workspace) -> Option<(String, String)> {
    if dir.as_os_str().is_empty() || !dir.join(file_name(dir, w)).is_file() {
        return None;
    }
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    Some((folder, head_branch(dir)?))
}

/// The branch named by a repository's HEAD, or `detached at <short hash>`. A `.git` file (a worktree or
/// submodule) points at the real git folder with `gitdir: <path>`.
fn head_branch(dir: &Path) -> Option<String> {
    let dot = dir.join(".git");
    let git = if dot.is_file() {
        let line = std::fs::read_to_string(&dot).ok()?;
        let target = PathBuf::from(line.trim().strip_prefix("gitdir:")?.trim());
        if target.is_absolute() { target } else { dir.join(target) }
    } else {
        dot
    };
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(branch) => Some(branch.to_string()),
        None => Some(format!("detached at {}", head.get(..7)?)),
    }
}

/// Never ask on a terminal; fail instead, so the app can say what is missing.
const ENV: [(&str, &str); 2] = [("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never")];

/// The credential helper that stores logins in this platform's keychain, when git has one here.
pub fn keychain_helper() -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some("osxkeychain")
    } else if cfg!(windows) {
        Some("manager")
    } else {
        ["/usr/lib/git-core", "/usr/libexec/git-core", "/usr/lib/git"]
            .iter()
            .any(|d| Path::new(d).join("git-credential-libsecret").exists())
            .then_some("libsecret")
    }
}

impl Repo<'_> {
    /// Run git; returns whether it succeeded, its log entry and what it printed.
    fn git(&self, args: &[&str]) -> (bool, String, String) {
        self.git_in(args, None)
    }

    fn git_in(&self, args: &[&str], stdin: Option<&str>) -> (bool, String, String) {
        let shown = args.join(" ");
        match self.host.run_with("git", args, &self.dir, &ENV, stdin) {
            Ok(o) => (o.success, format!("$ git {shown}\n{}{}", o.stdout, o.stderr), o.stdout),
            Err(e) => (false, format!("$ git {shown}\n{e}\n"), String::new()),
        }
    }

    /// Git with the keychain helper added for commands that may need a login.
    fn git_net(&self, args: &[&str]) -> (bool, String, String) {
        match self.helper() {
            Some(h) => {
                let mut all = vec!["-c".to_string(), format!("credential.helper={h}")];
                all.extend(args.iter().map(|a| (*a).to_string()));
                let refs: Vec<&str> = all.iter().map(String::as_str).collect();
                let (ok, log, out) = self.git(&refs);
                (ok, log.replacen(&format!("-c credential.helper={h} "), "", 1), out)
            }
            None => self.git(args),
        }
    }

    /// The keychain helper to add, when there is one and git has no helper configured.
    fn helper(&self) -> Option<&str> {
        let wanted = self.keychain.as_deref()?;
        self.configured_helpers().is_empty().then_some(wanted)
    }

    /// The credential helpers git will use, in order.
    fn configured_helpers(&self) -> Vec<String> {
        effective_helpers(&self.git(&["config", "--get-all", "credential.helper"]).2)
    }

    fn path(&self) -> PathBuf {
        self.dir.join(&self.file)
    }

    /// The collection file as the working tree has it, after an operation that changed it.
    fn read_collection(&self, log: String) -> Outcome {
        match std::fs::read_to_string(self.path()) {
            Ok(t) => Outcome {
                log,
                collection: Some(t),
                ..Outcome::default()
            },
            Err(e) => Outcome {
                log: format!(
                    "{log}\nNo {} on this branch ({e}); the collection was not changed.",
                    self.file
                ),
                ..Outcome::default()
            },
        }
    }

    /// Do `op`. `exported` is the collection as it stands in the app.
    pub fn run(&self, op: &Op, exported: &str) -> Outcome {
        if !self.dir.is_dir() {
            return note(format!("The folder {} does not exist.", self.dir.display()));
        }
        match self
            .host
            .run_with("git", &["rev-parse", "--git-dir"], &self.dir, &ENV, None)
        {
            Err(e) => return note(format!("Could not run git ({e}). Install git and try again.")),
            Ok(o) if !o.success && !self.dir.join(".git").exists() => {
                return note(format!(
                    "{} is not a git repository. Create one with git init, or clone one, first.",
                    self.dir.display()
                ));
            }
            Ok(_) => {}
        }
        match op {
            Op::Status => note(self.git(&["status", "--short", "--branch"]).1),
            Op::Commit(msg) => self.commit(msg, exported),
            Op::Pull => self.pull(),
            Op::Push => self.push(),
            Op::KeepMine => self.resolve("--ours"),
            Op::TakeTheirs => self.resolve("--theirs"),
            Op::Branches => self.branches(),
            Op::Switch(name) => self.switch(name, exported),
            Op::NewBranch(name) => self.new_branch(name),
            Op::Diff => self.diff(exported),
            Op::SaveLogin { user, token } => self.save_login(user, token),
        }
    }

    fn commit(&self, msg: &str, exported: &str) -> Outcome {
        if self.committed().is_some_and(|c| same_collection(&c, exported)) {
            return note("Nothing to commit: the repository already has this version of the collection.".into());
        }
        if let Err(e) = std::fs::write(self.path(), exported) {
            return note(format!("Could not write {}: {e}", self.path().display()));
        }
        let mut log = self.git(&["add", "--", &self.file]).1;
        let m = if msg.trim().is_empty() {
            "Update collection"
        } else {
            msg.trim()
        };
        let (ok, out, _) = self.git(&["commit", "-m", m, "--", &self.file]);
        log += &out;
        if !ok
            && ["nothing to commit", "nothing added", "no changes added"]
                .iter()
                .any(|s| out.contains(s))
        {
            log += "\nNothing to commit: the repository already has this version of the collection.";
        } else if !ok && out.contains("Please tell me who you are") {
            log += "\nGit needs your name and email first: git config --global user.name \"Your Name\" and \
                    git config --global user.email you@example.com";
        }
        note(log)
    }

    fn pull(&self) -> Outcome {
        let (ok, mut log, _) = self.git_net(&["pull", "--no-rebase", "--no-edit"]);
        if !ok {
            let conflicts = self.conflicts();
            log += "\n";
            log += &if !conflicts.is_empty() {
                format!(
                    "Merge conflicts in: {}. Your collection was not changed. Choose Keep mine or Take theirs to \
                     resolve them.",
                    conflicts.join(", ")
                )
            } else if let Some(hint) = login_hint(&log) {
                hint
            } else {
                "The pull did not apply. Your collection was not changed.".into()
            };
            return note(log);
        }
        self.read_collection(log)
    }

    fn push(&self) -> Outcome {
        let current = self.current_branch();
        let has_upstream = self.git(&["rev-parse", "--abbrev-ref", "@{upstream}"]).0;
        let (ok, mut log, _) = if has_upstream || current.is_empty() {
            self.git_net(&["push"])
        } else {
            // A new branch: publish it and remember where it goes.
            self.git_net(&["push", "-u", "origin", &current])
        };
        if !ok && let Some(hint) = login_hint(&log) {
            log += "\n";
            log += &hint;
        }
        note(log)
    }

    fn resolve(&self, side: &str) -> Outcome {
        let conflicts = self.conflicts();
        if conflicts.is_empty() {
            return note("No merge conflicts to resolve.".into());
        }
        let mut checkout = vec!["checkout", side, "--"];
        checkout.extend(conflicts.iter().map(String::as_str));
        let mut log = self.git(&checkout).1;
        let mut add = vec!["add", "--"];
        add.extend(conflicts.iter().map(String::as_str));
        log += &self.git(&add).1;
        log += &self.git(&["commit", "--no-edit"]).1;
        self.read_collection(log)
    }

    fn conflicts(&self) -> Vec<String> {
        conflicted_files(&self.git(&["status", "--porcelain"]).2)
    }

    fn current_branch(&self) -> String {
        self.git(&["branch", "--show-current"]).2.trim().to_string()
    }

    fn list_branches(&self) -> Branches {
        let lines = |args: &[&str]| -> Vec<String> {
            self.git(args)
                .2
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        };
        let local = lines(&["branch", "--format=%(refname:short)"]);
        let remote = lines(&["branch", "-r", "--format=%(refname:short)"])
            .into_iter()
            // `origin/HEAD` is a pointer, and `origin` alone is how newer git shows it.
            .filter(|r| r.contains('/') && !r.ends_with("/HEAD"))
            .filter(|r| {
                !local
                    .iter()
                    .any(|l| r.split_once('/').is_some_and(|(_, name)| name == l))
            })
            .collect();
        Branches {
            current: self.current_branch(),
            local,
            remote,
        }
    }

    fn branches(&self) -> Outcome {
        let _ = self.git_net(&["fetch", "--prune"]);
        let b = self.list_branches();
        let mut log = format!("On branch {}", if b.current.is_empty() { "(none)" } else { &b.current });
        if !b.local.is_empty() {
            log += &format!("\nLocal: {}", b.local.join(", "));
        }
        if !b.remote.is_empty() {
            log += &format!("\nOn the remote only: {}", b.remote.join(", "));
        }
        Outcome {
            log,
            branches: Some(b),
            ..Outcome::default()
        }
    }

    /// The collection file as the last commit has it, or `None` before the first commit of it.
    fn committed(&self) -> Option<String> {
        let (ok, _, out) = self.git(&["show", &format!("HEAD:{}", self.file)]);
        ok.then_some(out)
    }

    fn switch(&self, name: &str, exported: &str) -> Outcome {
        let name = name.trim();
        if name.is_empty() {
            return note("Choose a branch to switch to.".into());
        }
        if self.committed().is_some_and(|c| !same_collection(&c, exported)) {
            return note(format!(
                "This collection has changes that are not committed. Commit them, or undo them, before switching to \
                 {name}."
            ));
        }
        let (ok, log, _) = match name.split_once('/') {
            // A remote branch gets a local branch that tracks it.
            Some((remote, local)) if self.is_remote(remote) => self.git(&["switch", "--track", "-c", local, name]),
            _ => self.git(&["switch", name]),
        };
        if !ok {
            return note(format!(
                "{log}\nCould not switch to {name}. The collection was not changed."
            ));
        }
        let mut out = self.read_collection(log);
        out.branches = Some(self.list_branches());
        out
    }

    fn is_remote(&self, name: &str) -> bool {
        self.git(&["remote"]).2.lines().any(|r| r.trim() == name)
    }

    fn new_branch(&self, name: &str) -> Outcome {
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return note("Enter a branch name without spaces.".into());
        }
        let (ok, mut log, _) = self.git(&["switch", "-c", name]);
        if ok {
            log += &format!("\nNow on {name}. Push to publish it.");
        }
        Outcome {
            log,
            branches: Some(self.list_branches()),
            ..Outcome::default()
        }
    }

    fn diff(&self, exported: &str) -> Outcome {
        let Some(before) = self.committed() else {
            return note(format!(
                "{} has not been committed yet. Save & Commit adds it to the repository.",
                self.file
            ));
        };
        if same_collection(&before, exported) {
            return Outcome {
                log: "No changes since the last commit.".into(),
                diff: Some(Diff::default()),
                ..Outcome::default()
            };
        }
        let summary = summarize(&before, exported);
        let text = self.text_diff(&before, exported);
        let mut log = if summary.is_empty() {
            "Changes since the last commit:".to_string()
        } else {
            format!("Changes since the last commit:\n{}", summary.join("\n"))
        };
        if !text.is_empty() {
            log += "\n\n";
            log += &text;
        }
        Outcome {
            log,
            diff: Some(Diff { summary, text }),
            ..Outcome::default()
        }
    }

    /// A unified diff of two texts, by git so it reads like every other diff.
    fn text_diff(&self, before: &str, after: &str) -> String {
        let stem = format!(
            "rustomnia-diff-{}-{}",
            std::process::id(),
            DIFF_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let a = std::env::temp_dir().join(format!("{stem}-committed"));
        let b = std::env::temp_dir().join(format!("{stem}-current"));
        let text = match std::fs::write(&a, before).and_then(|()| std::fs::write(&b, after)) {
            Ok(()) => {
                let (a_s, b_s) = (a.display().to_string(), b.display().to_string());
                // `diff --no-index` exits 1 when the files differ, so its output counts either way.
                let out = self
                    .git(&[
                        "diff",
                        "--no-index",
                        "--no-color",
                        "-U2",
                        "--",
                        a_s.as_str(),
                        b_s.as_str(),
                    ])
                    .2;
                strip_header(&out)
            }
            Err(_) => String::new(),
        };
        let _ = std::fs::remove_file(&a);
        let _ = std::fs::remove_file(&b);
        text
    }

    fn save_login(&self, user: &str, token: &str) -> Outcome {
        if user.trim().is_empty() || token.is_empty() {
            return note("Enter a user name and a token (or password) to save.".into());
        }
        let (_, _, url) = self.git(&["remote", "get-url", "origin"]);
        let url = url.trim();
        let Some((protocol, host)) = https_host(url) else {
            return note(if url.is_empty() {
                "This repository has no origin remote to log in to.".into()
            } else {
                "The origin remote does not use HTTPS, so git logs in with your SSH key instead of a token.".into()
            });
        };
        let Some(helper) = self
            .helper()
            .or_else(|| (!self.configured_helpers().is_empty()).then_some(""))
        else {
            return note(
                "No credential helper is available to keep the login. Install git's libsecret helper, or set \
                 credential.helper in your git config."
                    .into(),
            );
        };
        let input = format!(
            "protocol={protocol}\nhost={host}\nusername={}\npassword={token}\n\n",
            user.trim()
        );
        let config = format!("credential.helper={helper}");
        let args: Vec<&str> = if helper.is_empty() {
            vec!["credential", "approve"]
        } else {
            vec!["-c", &config, "credential", "approve"]
        };
        let (ok, _, _) = self.git_in(&args, Some(&input));
        let place = helper_name(helper);
        note(if ok {
            format!("Saved the login for {} on {host} in {place}.", user.trim())
        } else {
            format!("Could not save the login in {place}.")
        })
    }
}

static DIFF_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Where a credential helper keeps logins, in words.
fn helper_name(helper: &str) -> String {
    match helper {
        "" => "git's credential helper".into(),
        "osxkeychain" => "the macOS Keychain".into(),
        "manager" => "Git Credential Manager".into(),
        other => format!("the system keychain ({other})"),
    }
}

/// Whether two exports hold the same collection: they may differ only in when they were exported.
fn same_collection(a: &str, b: &str) -> bool {
    fn body(t: &str) -> Vec<&str> {
        t.lines()
            .filter(|l| !l.trim_start().starts_with("\"__export_date\""))
            .map(str::trim_end)
            .filter(|l| !l.is_empty())
            .collect()
    }
    body(a) == body(b)
}

fn note(log: String) -> Outcome {
    Outcome {
        log,
        ..Outcome::default()
    }
}

/// The helpers in `git config --get-all credential.helper` output that git will use: an empty value clears the
/// ones before it, as a repository does to turn off a helper set for the whole machine.
fn effective_helpers(listed: &str) -> Vec<String> {
    let mut out = vec![];
    for line in listed.lines() {
        if line.trim().is_empty() {
            out.clear();
        } else {
            out.push(line.trim().to_string());
        }
    }
    out
}

/// A plain-language note for a failed network command that looks like a missing or refused login.
fn login_hint(log: &str) -> Option<String> {
    let l = log.to_ascii_lowercase();
    [
        "authentication failed",
        "could not read username",
        "terminal prompts disabled",
        "permission denied",
        "403",
    ]
    .iter()
    .any(|s| l.contains(s))
    .then(|| "The remote refused the login. Save a user name and token below, then try again.".into())
}

/// The protocol and host of an HTTPS remote URL, without any user name in it.
fn https_host(url: &str) -> Option<(&'static str, String)> {
    let rest = url
        .strip_prefix("https://")
        .map(|r| ("https", r))
        .or_else(|| url.strip_prefix("http://").map(|r| ("http", r)))?;
    let (protocol, rest) = rest;
    let authority = rest.split('/').next()?;
    let host = authority.rsplit('@').next()?;
    (!host.is_empty()).then(|| (protocol, host.to_string()))
}

/// A `git diff` without its `diff --git`, `index` and file name lines, which only name temporary files.
fn strip_header(out: &str) -> String {
    out.lines()
        .skip_while(|l| !l.starts_with("@@"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The files git reports as unmerged in `git status --porcelain` output. Unmerged pairs are `UU`, `AA`, `DD`,
/// `AU`, `UA`, `DU` and `UD`.
pub fn conflicted_files(porcelain: &str) -> Vec<String> {
    porcelain
        .lines()
        .filter(|line| line.len() > 3 && matches!(line.get(..2), Some("UU" | "AA" | "DD" | "AU" | "UA" | "DU" | "UD")))
        .map(|line| line[3..].trim().trim_matches('"').to_string())
        .collect()
}

/// What changed between two exports of a collection, one line per request, folder or environment.
pub fn summarize(before: &str, after: &str) -> Vec<String> {
    let parse = |t: &str| {
        io::import_exact(t)
            .ok()
            .and_then(|mut w| (!w.is_empty()).then(|| w.remove(0)))
    };
    let (Some(a), Some(b)) = (parse(before), parse(after)) else {
        return vec![];
    };
    let kind = |w: &Workspace, id: &str| {
        w.items
            .iter()
            .find(|i| i.id == id)
            .map_or("Request", |i| if i.is_folder() { "Folder" } else { "Request" })
    };
    let mut out = vec![];
    for it in &b.items {
        match a.items.iter().find(|x| x.id == it.id) {
            None => out.push(format!("+ {} added: {}", kind(&b, &it.id), it.name)),
            Some(old) => {
                if old.name != it.name {
                    out.push(format!("~ {} renamed: {} → {}", kind(&b, &it.id), old.name, it.name));
                }
                let same = serde_json::to_value(&old.kind).ok() == serde_json::to_value(&it.kind).ok()
                    && old.parent == it.parent;
                if !same {
                    out.push(format!("~ {} changed: {}", kind(&b, &it.id), it.name));
                }
            }
        }
    }
    for it in a.items.iter().filter(|x| !b.items.iter().any(|y| y.id == x.id)) {
        out.push(format!("- {} removed: {}", kind(&a, &it.id), it.name));
    }
    if a.base_env != b.base_env {
        out.push("~ Base environment changed".into());
    }
    for e in &b.environments {
        match a.environments.iter().find(|x| x.id == e.id) {
            None => out.push(format!("+ Environment added: {}", e.name)),
            Some(old) if old.data != e.data || old.name != e.name => {
                out.push(format!("~ Environment changed: {}", e.name));
            }
            Some(_) => {}
        }
    }
    for e in a
        .environments
        .iter()
        .filter(|x| !b.environments.iter().any(|y| y.id == x.id))
    {
        out.push(format!("- Environment removed: {}", e.name));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests;
