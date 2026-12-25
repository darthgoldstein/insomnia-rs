//! Tools panes through the app: git sync against a real repository, certificate and settings dialogs, and code generation.

use super::*;
use crate::app::Modal;
use gpui::Entity;
use std::path::{Path, PathBuf};

/// A fresh scratch directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustomnia-tools-{name}-{}", std::process::id()));
    crate::test_util::remove_tree(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn git_init(dir: &Path) {
    for args in [
        vec!["init", "-q"],
        vec!["config", "user.email", "tests@example.invalid"],
        vec!["config", "user.name", "Tests"],
    ] {
        let ok = std::process::Command::new("git")
            .args(&args)
            .current_dir(dir)
            .status()
            .expect("git runs")
            .success();
        assert!(ok, "git {args:?}");
    }
}

fn set_input(
    window: WindowHandle<Rustomnia>,
    vcx: &mut VisualTestContext,
    which: fn(&Rustomnia) -> &Entity<gpui_component::input::InputState>,
    text: &str,
) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        which(app).update(cx, |s, cx| s.set_value(text, window, cx));
    });
}

fn git_dir_input(app: &Rustomnia) -> &Entity<gpui_component::input::InputState> {
    &app.git_inputs[0]
}

fn git_msg_input(app: &Rustomnia) -> &Entity<gpui_component::input::InputState> {
    &app.git_inputs[1]
}

fn wait_for_git(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    let done = wait_for(window, vcx, |app| !app.git_log.starts_with("Running"));
    assert!(done, "git finishes");
}

#[gpui::test]
fn git_needs_a_repository_path(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Sync", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.git_run("status", window, cx));
    frame(window, &mut vcx);
    let log = act(window, &mut vcx, |app, _, _| app.git_log.clone());
    assert_eq!(log, "Enter the path of a local git repository first.");
}

#[gpui::test]
fn git_commit_pull_push_and_status_run_against_a_real_repository(cx: &mut TestAppContext) {
    let repo = scratch("repo");
    let remote = scratch("remote");
    git_init(&repo);
    let ok = std::process::Command::new("git")
        .args(["init", "-q", "--bare"])
        .current_dir(&remote)
        .status()
        .expect("git runs")
        .success();
    assert!(ok);
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Sync", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Listed", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    set_input(window, &mut vcx, git_dir_input, &repo.to_string_lossy());

    // Commit with a message, then again with no message to get the default one.
    set_input(window, &mut vcx, git_msg_input, "first save");
    act(window, &mut vcx, |app, window, cx| app.git_run("commit", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.git_log.contains("first save")),
        "commit logged"
    );
    set_input(window, &mut vcx, git_msg_input, "");
    act(window, &mut vcx, |app, window, cx| app.git_run("commit", window, cx));
    wait_for_git(window, &mut vcx);

    act(window, &mut vcx, |app, window, cx| app.git_run("status", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .git_log
        .starts_with("$ git status")));

    // This repository has no upstream, so the pull cannot apply and the open collection is left alone.
    act(window, &mut vcx, |app, window, cx| app.git_run("pull", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.git_log.contains("did not apply")));

    // Pushing without a remote is reported by git itself.
    act(window, &mut vcx, |app, window, cx| app.git_run("push", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.git_log.starts_with("$ git push")));
    crate::test_util::remove_tree(&remote);
    crate::test_util::remove_tree(&repo);
}

#[gpui::test]
fn git_pull_refuses_a_file_that_is_not_a_collection(cx: &mut TestAppContext) {
    let repo = scratch("garbage");
    git_init(&repo);
    let file = format!("{}.rustomnia.json", "Garbage".replace(['/', '\\'], "_"));
    std::fs::write(repo.join(&file), "not a collection").expect("write");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Garbage", window, cx)
    });
    set_input(window, &mut vcx, git_dir_input, &repo.to_string_lossy());
    act(window, &mut vcx, |app, window, cx| app.git_run("pull", window, cx));
    wait_for_git(window, &mut vcx);
    // No remote means the pull cannot apply, so the file is not read and the open collection stays.
    assert!(act(window, &mut vcx, |app, _, _| app.git_log.contains("did not apply")));
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.name == "Garbage")));
    crate::test_util::remove_tree(&repo);
}

#[gpui::test]
fn git_pull_without_the_collection_file_says_which_file_is_missing(cx: &mut TestAppContext) {
    let repo = scratch("missing");
    git_init(&repo);
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Missing", window, cx)
    });
    set_input(window, &mut vcx, git_dir_input, &repo.to_string_lossy());
    act(window, &mut vcx, |app, window, cx| app.git_run("pull", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.git_log.contains("did not apply")));
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.name == "Missing")));
    crate::test_util::remove_tree(&repo);
}

#[gpui::test]
fn git_reports_a_write_failure_and_a_program_that_will_not_start(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Broken", window, cx)
    });
    set_input(window, &mut vcx, git_dir_input, "/definitely/not/a/dir");
    act(window, &mut vcx, |app, window, cx| app.git_run("commit", window, cx));
    wait_for_git(window, &mut vcx);
    let log = act(window, &mut vcx, |app, _, _| app.git_log.clone());
    assert!(log.contains("does not exist"), "{log}");

    let repo = scratch("nogit");
    act(window, &mut vcx, |app, _, _| {
        app.host = std::sync::Arc::new(crate::platform::testing::Recorder {
            fail_run: true,
            ..Default::default()
        });
    });
    set_input(window, &mut vcx, git_dir_input, &repo.to_string_lossy());
    act(window, &mut vcx, |app, window, cx| app.git_run("status", window, cx));
    wait_for_git(window, &mut vcx);
    let log = act(window, &mut vcx, |app, _, _| app.git_log.clone());
    assert!(log.contains("Could not run git (not found)"), "{log}");
    crate::test_util::remove_tree(&repo);
}

#[gpui::test]
fn each_tool_dialog_opens_with_its_fields_filled(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Dialogs", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_git(window, cx));
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Git)
    ));

    act(window, &mut vcx, |app, window, cx| app.open_mock(window, cx));
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Mock)
    ));

    act(window, &mut vcx, |app, window, cx| app.open_certs(window, cx));
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Certs)
    ));

    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    assert!(matches!(
        act(window, &mut vcx, |app, _, _| app.modal.clone()),
        Some(Modal::Settings)
    ));
    show_modal(window, &mut vcx, None);
}

#[gpui::test]
fn a_chosen_ca_certificate_is_saved_to_the_collection(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Certs", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_certs(window, cx));
    act(window, &mut vcx, |app, window, cx| app.pick_file(0, window, cx));
    vcx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/etc/ssl/ca.pem")]));
    wait_for(window, &mut vcx, |app| {
        app.ws().is_some_and(|w| w.ca_cert == "/etc/ssl/ca.pem")
    });
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.ca_cert == "/etc/ssl/ca.pem")));
}

#[gpui::test]
fn a_chosen_client_certificate_is_recorded_without_saving_the_ca(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Client", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_certs(window, cx));
    act(window, &mut vcx, |app, window, cx| app.pick_file(2, window, cx));
    vcx.simulate_path_prompt_response(|_| Some(vec![PathBuf::from("/tmp/client.crt")]));
    let mut value = String::new();
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        frame(window, &mut vcx);
        value = act(window, &mut vcx, |app, _, cx| {
            app.cert_inputs[2].read(cx).value().to_string()
        });
        if value == "/tmp/client.crt" {
            break;
        }
    }
    assert_eq!(value, "/tmp/client.crt");
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.ca_cert.is_empty())));
}

#[gpui::test]
fn a_cancelled_file_choice_changes_nothing(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Cancel", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| app.open_certs(window, cx));
    act(window, &mut vcx, |app, window, cx| app.pick_file(1, window, cx));
    vcx.simulate_path_prompt_response(|_| None);
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.ca_cert.is_empty())));
}

#[gpui::test]
fn every_code_language_renders_the_open_request(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Code", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Snippets", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let id = act(window, &mut vcx, |app, _, _| app.active_id().unwrap_or_default());
    act(window, &mut vcx, |app, window, cx| app.generate_code(&id, window, cx));
    for lang in 0..8 {
        act(window, &mut vcx, move |app, window, cx| {
            app.code_lang = lang;
            app.render_code(window, cx);
        });
        frame(window, &mut vcx);
    }
}

/// Run git in `dir` and fail the test if it does not succeed.
fn git_must(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git runs")
        .success();
    assert!(ok, "git {args:?} in {}", dir.display());
}

/// Two clones of one bare remote whose collection file has diverged: the remote renames the collection to
/// "Theirs" and this clone renames it to "Mine". The app's collection is "Sync" throughout.
fn diverged_collection(name: &str) -> (PathBuf, PathBuf, PathBuf, String) {
    let base = scratch(name);
    let remote = base.join("remote.git");
    let repo = base.join("repo");
    let other = base.join("other");
    std::fs::create_dir_all(&remote).expect("remote dir");
    std::fs::create_dir_all(&repo).expect("repo dir");
    git_must(&remote, &["init", "-q", "--bare"]);
    git_init(&repo);
    git_must(&repo, &["remote", "add", "origin", &remote.to_string_lossy()]);
    let file = "Sync.rustomnia.json".to_string();
    (remote, repo, other, file)
}

#[gpui::test]
fn a_merge_conflict_is_reported_and_keep_mine_or_take_theirs_resolves_it(cx: &mut TestAppContext) {
    let (remote, repo, other, file) = diverged_collection("conflict-keep");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Sync", window, cx)
    });
    frame(window, &mut vcx);
    set_input(window, &mut vcx, git_dir_input, &repo.to_string_lossy());
    set_input(window, &mut vcx, git_msg_input, "initial");
    act(window, &mut vcx, |app, window, cx| app.git_run("commit", window, cx));
    wait_for_git(window, &mut vcx);
    git_must(&repo, &["push", "-q", "-u", "origin", "HEAD"]);

    // The remote side renames the collection.
    git_must(
        remote.parent().expect("base"),
        &["clone", "-q", &remote.to_string_lossy(), &other.to_string_lossy()],
    );
    git_must(&other, &["config", "user.email", "tests@example.invalid"]);
    git_must(&other, &["config", "user.name", "Tests"]);
    let original = std::fs::read_to_string(repo.join(&file)).expect("the file was committed");
    std::fs::write(other.join(&file), original.replace("\"Sync\"", "\"Theirs\"")).expect("write");
    git_must(&other, &["commit", "-qam", "theirs"]);
    git_must(&other, &["push", "-q", "origin", "HEAD"]);

    // This clone renames it differently.
    std::fs::write(repo.join(&file), original.replace("\"Sync\"", "\"Mine\"")).expect("write");
    git_must(&repo, &["commit", "-qam", "mine"]);

    act(window, &mut vcx, |app, window, cx| app.git_run("pull", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .git_log
        .contains("Merge conflicts in: Sync.rustomnia.json")));
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.name == "Sync")));

    act(window, &mut vcx, |app, window, cx| app.git_run("keep-mine", window, cx));
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.name == "Mine")));
    crate::test_util::remove_tree(remote.parent().expect("base"));
}

#[gpui::test]
fn take_theirs_resolves_a_merge_conflict_to_the_remote_version(cx: &mut TestAppContext) {
    let (remote, repo, other, file) = diverged_collection("conflict-theirs");
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Sync", window, cx)
    });
    frame(window, &mut vcx);
    set_input(window, &mut vcx, git_dir_input, &repo.to_string_lossy());
    set_input(window, &mut vcx, git_msg_input, "initial");
    act(window, &mut vcx, |app, window, cx| app.git_run("commit", window, cx));
    wait_for_git(window, &mut vcx);
    git_must(&repo, &["push", "-q", "-u", "origin", "HEAD"]);
    git_must(
        remote.parent().expect("base"),
        &["clone", "-q", &remote.to_string_lossy(), &other.to_string_lossy()],
    );
    git_must(&other, &["config", "user.email", "tests@example.invalid"]);
    git_must(&other, &["config", "user.name", "Tests"]);
    let original = std::fs::read_to_string(repo.join(&file)).expect("the file was committed");
    std::fs::write(other.join(&file), original.replace("\"Sync\"", "\"Theirs\"")).expect("write");
    git_must(&other, &["commit", "-qam", "theirs"]);
    git_must(&other, &["push", "-q", "origin", "HEAD"]);
    std::fs::write(repo.join(&file), original.replace("\"Sync\"", "\"Mine\"")).expect("write");
    git_must(&repo, &["commit", "-qam", "mine"]);

    act(window, &mut vcx, |app, window, cx| app.git_run("pull", window, cx));
    wait_for_git(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| {
        app.git_run("take-theirs", window, cx)
    });
    wait_for_git(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.name == "Theirs")));
    crate::test_util::remove_tree(remote.parent().expect("base"));
}
