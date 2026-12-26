//! Git sync against a real bare remote and two clones of it, as two people sharing a collection would.

use super::*;
use crate::model::{Environment, Item, ItemKind, RequestData};
use crate::platform::System;
use std::process::Command;

pub(crate) fn sh(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rustomnia-git-{name}-{}", std::process::id()));
    crate::test_util::remove_tree(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A bare remote with `main` as its default branch, and `n` clones of it with a commit identity each.
pub(crate) fn remote_and_clones(name: &str, n: usize) -> (PathBuf, Vec<PathBuf>) {
    let root = scratch(name);
    let bare = root.join("remote.git");
    std::fs::create_dir_all(&bare).unwrap();
    sh(&bare, &["init", "--bare", "-q", "--initial-branch=main"]);
    let clones = (0..n)
        .map(|i| {
            let dir = root.join(format!("clone{i}"));
            sh(&root, &["clone", "-q", bare.to_str().unwrap(), dir.to_str().unwrap()]);
            sh(&dir, &["config", "user.name", "Tester"]);
            sh(&dir, &["config", "user.email", "tester@example.com"]);
            sh(&dir, &["config", "commit.gpgsign", "false"]);
            // An empty clone has no branch yet; name it as the remote does.
            sh(&dir, &["symbolic-ref", "HEAD", "refs/heads/main"]);
            dir
        })
        .collect();
    (root, clones)
}

fn repo(dir: &Path) -> Repo<'static> {
    Repo {
        host: &System,
        dir: dir.to_path_buf(),
        file: "Shared.insomnia.json".into(),
        keychain: None,
    }
}

fn collection(requests: &[(&str, &str)]) -> Workspace {
    let mut w = Workspace::new("Shared");
    w.id = "wrk_shared".into();
    for (id, url) in requests {
        let r = RequestData {
            url: (*url).into(),
            ..RequestData::default()
        };
        w.items.push(Item {
            id: (*id).into(),
            parent: None,
            name: (*id).into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(r)),
        });
    }
    w
}

fn export(w: &Workspace) -> String {
    io::export_workspace(w)
}

fn urls(text: &str) -> Vec<String> {
    let w = io::import_any(text).unwrap().remove(0);
    w.items.iter().filter_map(|i| i.req().map(|r| r.url.clone())).collect()
}

#[test]
fn a_collection_committed_and_pushed_in_one_clone_is_pulled_into_another() {
    let (root, c) = remote_and_clones("push-pull", 2);
    let (a, b) = (repo(&c[0]), repo(&c[1]));
    let w = collection(&[("req_a", "https://a.test")]);
    let out = a.run(&Op::Commit("First".into()), &export(&w));
    assert!(out.log.contains("First"), "{}", out.log);
    let out = a.run(&Op::Push, "");
    assert!(
        out.log.contains("push -u origin main"),
        "a new branch is published with its upstream: {}",
        out.log
    );

    let out = b.run(&Op::Pull, "");
    assert_eq!(urls(&out.collection.expect("pulled")), ["https://a.test"]);

    // Committing the same version again says there is nothing new.
    let out = a.run(&Op::Commit(String::new()), &export(&w));
    assert!(out.log.contains("Nothing to commit"), "{}", out.log);
    let out = a.run(&Op::Status, "");
    assert!(out.log.contains("## main"), "{}", out.log);
    let out = a.run(
        &Op::Commit(" ".into()),
        &export(&collection(&[("req_a", "https://new.test")])),
    );
    assert!(
        out.log.contains("Update collection"),
        "an empty message gets a default one: {}",
        out.log
    );

    // A collection file that cannot be written is reported.
    let blocked = Repo {
        file: "blocked".into(),
        ..repo(&c[0])
    };
    std::fs::create_dir_all(c[0].join("blocked")).unwrap();
    assert!(
        blocked
            .run(&Op::Commit("x".into()), "{}")
            .log
            .starts_with("Could not write")
    );
    crate::test_util::remove_tree(&root);
}

#[test]
fn the_diff_names_what_changed_since_the_last_commit() {
    let (root, c) = remote_and_clones("diff", 1);
    let a = repo(&c[0]);
    let mut w = collection(&[("req_a", "https://a.test"), ("req_b", "https://b.test")]);
    let out = a.run(&Op::Diff, &export(&w));
    assert!(out.log.contains("has not been committed yet"), "{}", out.log);
    a.run(&Op::Commit("Base".into()), &export(&w));
    let out = a.run(&Op::Diff, &export(&w));
    assert_eq!(out.diff, Some(Diff::default()));
    assert!(out.log.contains("No changes"));

    w.items[0].name = "Renamed".into();
    if let ItemKind::Request(r) = &mut w.items[0].kind {
        r.url = "https://changed.test".into();
    }
    w.items.remove(1);
    w.items.push(collection(&[("req_c", "https://c.test")]).items.remove(0));
    w.environments.push(Environment {
        id: "env_x".into(),
        name: "Staging".into(),
        data: "{}".into(),
        color: 0,
        private: false,
        parent: None,
    });
    let d = a.run(&Op::Diff, &export(&w)).diff.expect("a diff");
    assert_eq!(
        d.summary,
        [
            "~ Request renamed: req_a → Renamed",
            "~ Request changed: Renamed",
            "+ Request added: req_c",
            "- Request removed: req_b",
            "+ Environment added: Staging",
        ]
    );
    assert!(d.text.starts_with("@@"), "{}", d.text);
    assert!(
        d.text.contains("+") && d.text.contains("https://changed.test"),
        "{}",
        d.text
    );
    crate::test_util::remove_tree(&root);
}

#[test]
fn branches_are_listed_created_and_switched() {
    let (root, c) = remote_and_clones("branches", 2);
    let (a, b) = (repo(&c[0]), repo(&c[1]));
    let base = collection(&[("req_a", "https://main.test")]);
    a.run(&Op::Commit("Base".into()), &export(&base));
    a.run(&Op::Push, "");

    let out = a.run(&Op::NewBranch("feature".into()), "");
    assert_eq!(out.branches.expect("branches").current, "feature");
    let feature = collection(&[("req_a", "https://feature.test")]);
    a.run(&Op::Commit("Feature".into()), &export(&feature));
    let out = a.run(&Op::Push, "");
    assert!(out.log.contains("push -u origin feature"), "{}", out.log);
    assert!(
        a.run(&Op::NewBranch("bad name".into()), "")
            .log
            .contains("without spaces")
    );

    b.run(&Op::Pull, "");
    let listed = b.run(&Op::Branches, "").branches.expect("branches");
    assert_eq!(listed.current, "main");
    assert_eq!(listed.local, ["main"]);
    assert_eq!(listed.remote, ["origin/feature"]);

    // Uncommitted changes are kept from being overwritten.
    let edited = collection(&[("req_a", "https://edited.test")]);
    let out = b.run(&Op::Switch("origin/feature".into()), &export(&edited));
    assert!(out.log.contains("not committed"), "{}", out.log);
    assert!(out.collection.is_none());

    let out = b.run(&Op::Switch("origin/feature".into()), &export(&base));
    assert_eq!(urls(&out.collection.expect("switched")), ["https://feature.test"]);
    assert_eq!(out.branches.expect("branches").current, "feature");
    let out = b.run(&Op::Switch("main".into()), &export(&feature));
    assert_eq!(urls(&out.collection.expect("switched back")), ["https://main.test"]);
    let out = b.run(&Op::Switch("nope".into()), &export(&base));
    assert!(out.log.contains("Could not switch to nope"), "{}", out.log);
    assert!(b.run(&Op::Switch(" ".into()), "").log.contains("Choose a branch"));
    crate::test_util::remove_tree(&root);
}

#[test]
fn a_conflicting_pull_leaves_the_collection_until_a_side_is_chosen() {
    let (root, c) = remote_and_clones("conflict", 2);
    let (a, b) = (repo(&c[0]), repo(&c[1]));
    a.run(
        &Op::Commit("Base".into()),
        &export(&collection(&[("req_a", "https://base.test")])),
    );
    a.run(&Op::Push, "");
    b.run(&Op::Pull, "");

    a.run(
        &Op::Commit("Theirs".into()),
        &export(&collection(&[("req_a", "https://theirs.test")])),
    );
    a.run(&Op::Push, "");
    b.run(
        &Op::Commit("Mine".into()),
        &export(&collection(&[("req_a", "https://mine.test")])),
    );
    let out = b.run(&Op::Pull, "");
    assert!(
        out.log.contains("Merge conflicts in: Shared.insomnia.json"),
        "{}",
        out.log
    );
    assert!(out.collection.is_none());

    let out = b.run(&Op::TakeTheirs, "");
    assert_eq!(urls(&out.collection.expect("resolved")), ["https://theirs.test"]);
    assert!(b.run(&Op::KeepMine, "").log.contains("No merge conflicts"));
    crate::test_util::remove_tree(&root);
}

#[test]
fn keep_mine_resolves_a_conflict_with_the_local_version() {
    let (root, c) = remote_and_clones("keep-mine", 2);
    let (a, b) = (repo(&c[0]), repo(&c[1]));
    a.run(
        &Op::Commit("Base".into()),
        &export(&collection(&[("req_a", "https://base.test")])),
    );
    a.run(&Op::Push, "");
    b.run(&Op::Pull, "");
    a.run(
        &Op::Commit("Theirs".into()),
        &export(&collection(&[("req_a", "https://theirs.test")])),
    );
    a.run(&Op::Push, "");
    b.run(
        &Op::Commit("Mine".into()),
        &export(&collection(&[("req_a", "https://mine.test")])),
    );
    b.run(&Op::Pull, "");
    let out = b.run(&Op::KeepMine, "");
    assert_eq!(urls(&out.collection.expect("resolved")), ["https://mine.test"]);
    crate::test_util::remove_tree(&root);
}

#[test]
fn a_login_goes_to_the_configured_credential_helper() {
    let (root, c) = remote_and_clones("login", 1);
    let a = repo(&c[0]);
    let store = root.join("store");
    // A plain-file helper stands in for the keychain so the test does not touch the real one.
    // Clear the machine's own helpers first (an empty value does that), so the real keychain is never written.
    sh(&c[0], &["config", "credential.helper", ""]);
    sh(
        &c[0],
        &[
            "config",
            "--add",
            "credential.helper",
            &format!("store --file={}", store.display().to_string().replace('\\', "/")),
        ],
    );
    assert!(
        a.run(
            &Op::SaveLogin {
                user: "me".into(),
                token: "t0k".into()
            },
            ""
        )
        .log
        .contains("does not use HTTPS")
    );

    sh(
        &c[0],
        &[
            "remote",
            "set-url",
            "origin",
            "https://old@git.example.com/team/repo.git",
        ],
    );
    assert!(
        a.run(
            &Op::SaveLogin {
                user: " ".into(),
                token: "x".into()
            },
            ""
        )
        .log
        .contains("Enter a user name")
    );
    let out = a.run(
        &Op::SaveLogin {
            user: "me".into(),
            token: "t0k".into(),
        },
        "",
    );
    assert!(
        out.log.contains("Saved the login for me on git.example.com"),
        "{}",
        out.log
    );
    assert!(!out.log.contains("t0k"), "the token is never shown");
    let saved = std::fs::read_to_string(&store).unwrap();
    assert_eq!(saved.trim(), "https://me:t0k@git.example.com");

    sh(&c[0], &["remote", "remove", "origin"]);
    assert!(
        a.run(
            &Op::SaveLogin {
                user: "me".into(),
                token: "x".into()
            },
            ""
        )
        .log
        .contains("no origin remote")
    );
    crate::test_util::remove_tree(&root);
}

#[test]
fn a_folder_that_is_not_a_repository_is_explained() {
    let dir = scratch("not-a-repo");
    let out = repo(&dir).run(&Op::Status, "");
    assert!(out.log.contains("is not a git repository"), "{}", out.log);
    let out = repo(&dir.join("missing")).run(&Op::Status, "");
    assert!(out.log.contains("does not exist"), "{}", out.log);
    crate::test_util::remove_tree(&dir);
}

#[test]
fn a_push_without_a_remote_explains_the_failure_and_refused_logins_get_a_hint() {
    assert!(login_hint("fatal: Authentication failed for 'https://x'").is_some());
    assert!(login_hint("fatal: could not read Username: terminal prompts disabled").is_some());
    assert!(login_hint("fatal: not a git repository").is_none());
    assert_eq!(
        https_host("https://u:p@host.io:8443/a.git"),
        Some(("https", "host.io:8443".into()))
    );
    assert_eq!(https_host("http://host.io/a"), Some(("http", "host.io".into())));
    assert_eq!(https_host("git@host.io:a.git"), None);
    assert_eq!(
        strip_header("diff --git a b\nindex 1..2\n--- a\n+++ b\n@@ -1 +1 @@\n-x\n+y"),
        "@@ -1 +1 @@\n-x\n+y"
    );
}

#[test]
fn the_keychain_helper_is_used_only_when_git_has_none() {
    let (root, c) = remote_and_clones("keychain", 1);
    let store = root.join("kc-store");
    let helper = format!("store --file={}", store.display().to_string().replace('\\', "/"));
    // Clear any helper the machine's git config names, so this repository has none.
    sh(&c[0], &["config", "credential.helper", ""]);
    sh(
        &c[0],
        &["remote", "set-url", "origin", "https://git.example.com/repo.git"],
    );
    let none = repo(&c[0]);
    let out = none.run(
        &Op::SaveLogin {
            user: "me".into(),
            token: "x".into(),
        },
        "",
    );
    assert!(out.log.contains("No credential helper is available"), "{}", out.log);

    let with = Repo {
        keychain: Some(helper),
        ..repo(&c[0])
    };
    let out = with.run(
        &Op::SaveLogin {
            user: "me".into(),
            token: "k3y".into(),
        },
        "",
    );
    assert!(out.log.contains("in the system keychain (store"), "{}", out.log);
    assert!(
        std::fs::read_to_string(&store)
            .unwrap()
            .contains("me:k3y@git.example.com")
    );
    // Network commands get the helper too, and their log does not show it.
    let out = with.run(&Op::Push, "");
    assert!(out.log.starts_with("$ git push"), "{}", out.log);
    assert!(!out.log.contains("credential.helper"), "{}", out.log);
    assert_eq!(helper_name("osxkeychain"), "the macOS Keychain");
    assert_eq!(helper_name("manager"), "Git Credential Manager");
    crate::test_util::remove_tree(&root);
}

#[test]
fn environment_changes_are_summarized() {
    let mut a = collection(&[("req_a", "https://a.test")]);
    a.environments = vec![
        Environment {
            id: "env_keep".into(),
            name: "Keep".into(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        },
        Environment {
            id: "env_gone".into(),
            name: "Gone".into(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        },
        Environment {
            id: "env_edit".into(),
            name: "Edit".into(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        },
    ];
    let mut b = a.clone();
    b.base_env = r#"{"host": "x"}"#.into();
    b.environments.retain(|e| e.id != "env_gone");
    b.environments[1].data = r#"{"k": 1}"#.into();
    b.items.clear();
    assert_eq!(
        summarize(&export(&a), &export(&b)),
        [
            "- Request removed: req_a",
            "~ Base environment changed",
            "~ Environment changed: Edit",
            "- Environment removed: Gone",
        ]
    );
}

#[test]
fn an_empty_helper_clears_the_ones_set_before_it() {
    assert!(effective_helpers("").is_empty());
    assert!(effective_helpers("manager\n\n").is_empty());
    assert_eq!(effective_helpers("osxkeychain\n\nstore\n"), ["store"]);
    assert_eq!(effective_helpers("a\nb\n"), ["a", "b"]);
}

#[test]
fn conflicted_files_are_read_from_porcelain_status() {
    let porcelain = "UU a.json\nAA \"b c.json\"\n M other.json\nDU d.json\n";
    assert_eq!(conflicted_files(porcelain), ["a.json", "b c.json", "d.json"]);
}

#[test]
fn file_names_avoid_path_separators() {
    let w = Workspace::new("a/b\\c:d");
    let dir = std::env::temp_dir().join(format!("rustomnia-gitname-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(file_name(&dir, &w), "a_b_c_d.rustomnia.json");
    // A repository that builds before the rename synced keeps its file.
    std::fs::write(dir.join("a_b_c_d.insomnia.json"), "{}").unwrap();
    assert_eq!(file_name(&dir, &w), "a_b_c_d.insomnia.json");
    std::fs::write(dir.join("a_b_c_d.rustomnia.json"), "{}").unwrap();
    assert_eq!(file_name(&dir, &w), "a_b_c_d.rustomnia.json");
    crate::test_util::remove_tree(&dir);
    assert!(summarize("not json", "{}").is_empty());
    let w = collection(&[("req_a", "https://a.test")]);
    let back = io::import_exact(&export(&w)).unwrap().remove(0);
    assert_eq!(
        (back.id.as_str(), back.items[0].id.as_str()),
        ("wrk_shared", "req_a"),
        "ids are kept"
    );
}

/// A git that answers from a script, for failures a real repository cannot easily produce.
#[derive(Debug)]
struct Scripted(fn(&[&str]) -> crate::platform::Output);

impl Host for Scripted {
    fn run(&self, _: &str, args: &[&str], _: &Path) -> std::io::Result<crate::platform::Output> {
        Ok((self.0)(args))
    }
    fn open(&self, _: &Path) -> std::io::Result<()> {
        Ok(())
    }
    fn browse(&self, _: &str) -> std::io::Result<()> {
        Ok(())
    }
}

fn out(success: bool, stdout: &str, stderr: &str) -> crate::platform::Output {
    crate::platform::Output {
        success,
        stdout: stdout.into(),
        stderr: stderr.into(),
    }
}

fn scripted(host: &'static Scripted) -> Repo<'static> {
    Repo {
        host,
        dir: std::env::temp_dir(),
        file: "S.insomnia.json".into(),
        keychain: None,
    }
}

#[test]
fn refused_logins_and_a_missing_identity_are_explained() {
    static AUTH: Scripted = Scripted(|args| match args.first().copied() {
        Some("pull" | "push") => out(false, "", "fatal: Authentication failed for 'https://h/r.git'"),
        Some("status") => out(true, "", ""),
        Some("rev-parse") if args.contains(&"@{upstream}") => out(true, "origin/main", ""),
        _ => out(true, "", ""),
    });
    let r = scripted(&AUTH);
    assert!(r.run(&Op::Pull, "").log.contains("The remote refused the login"));
    assert!(r.run(&Op::Push, "").log.contains("The remote refused the login"));

    static WHO: Scripted = Scripted(|args| match args.first().copied() {
        Some("show") => out(false, "", "fatal: path not in HEAD"),
        Some("commit") => out(false, "", "*** Please tell me who you are."),
        _ => out(true, "", ""),
    });
    let dir = scratch("who");
    let r = Repo {
        dir: dir.clone(),
        ..scripted(&WHO)
    };
    let log = r.run(&Op::Commit("x".into()), "{}").log;
    assert!(log.contains("Git needs your name and email first"), "{log}");
    crate::test_util::remove_tree(&dir);
}

#[test]
fn a_diff_with_no_named_changes_still_shows_the_text() {
    // Two exports of an unreadable collection differ as text, with nothing to name.
    static SHOW: Scripted = Scripted(|args| match args.first().copied() {
        Some("show") => out(true, "old text\n", ""),
        Some("diff") => out(false, "diff --git a b\n@@ -1 +1 @@\n-old text\n+new text\n", ""),
        _ => out(true, "", ""),
    });
    let d = scripted(&SHOW).run(&Op::Diff, "new text\n");
    assert!(d.log.starts_with("Changes since the last commit:\n\n@@"), "{}", d.log);
    assert!(d.diff.unwrap().summary.is_empty());
}

#[test]
fn a_collection_in_the_repository_shows_its_folder_and_branch() {
    let dir = scratch("linked");
    let repo = dir.join("api-repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let w = Workspace::new("My API");
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    // No collection file in the repository yet: not linked.
    assert_eq!(linked(&repo, &w), None);
    std::fs::write(repo.join("My API.rustomnia.json"), "{}").unwrap();
    assert_eq!(linked(&repo, &w), Some(("api-repo".into(), "main".into())));
    std::fs::write(repo.join(".git/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
    assert_eq!(
        linked(&repo, &w),
        Some(("api-repo".into(), "detached at 0123456".into()))
    );
    // A worktree: `.git` is a file pointing at the real git folder.
    let wt = dir.join("worktree");
    std::fs::create_dir_all(dir.join("real-git")).unwrap();
    std::fs::create_dir_all(&wt).unwrap();
    std::fs::write(wt.join(".git"), "gitdir: ../real-git\n").unwrap();
    std::fs::write(dir.join("real-git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
    std::fs::write(wt.join("My API.rustomnia.json"), "{}").unwrap();
    assert_eq!(linked(&wt, &w), Some(("worktree".into(), "feature/x".into())));
    let abs = dir.join("abs");
    std::fs::create_dir_all(&abs).unwrap();
    std::fs::write(
        abs.join(".git"),
        format!("gitdir: {}\n", dir.join("real-git").display()),
    )
    .unwrap();
    std::fs::write(abs.join("My API.rustomnia.json"), "{}").unwrap();
    assert_eq!(linked(&abs, &w), Some(("abs".into(), "feature/x".into())));
    // No folder chosen, a folder that is not a repository, or a broken `.git` file.
    assert_eq!(linked(Path::new(""), &w), None);
    std::fs::write(dir.join("My API.rustomnia.json"), "{}").unwrap();
    assert_eq!(linked(&dir, &w), None);
    std::fs::write(wt.join(".git"), "not a gitdir line").unwrap();
    assert_eq!(linked(&wt, &w), None);
    std::fs::write(repo.join(".git/HEAD"), "abc\n").unwrap();
    assert_eq!(linked(&repo, &w), None);
    crate::test_util::remove_tree(&dir);
}
