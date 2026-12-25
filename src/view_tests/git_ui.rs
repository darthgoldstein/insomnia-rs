//! The Git sync dialog against a real bare remote: branches, switching, the diff and saving a login.

use super::request_view::click;
use super::*;
use crate::gitsync::tests::{remote_and_clones, sh};
use crate::model::ReqProto;

fn wait_for_git(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    assert!(
        wait_for(window, vcx, |app| !app.git_log.starts_with("Running")),
        "git finishes"
    );
}

fn run(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, op: &'static str) -> String {
    act(window, vcx, move |app, window, cx| app.git_run(op, window, cx));
    wait_for_git(window, vcx);
    act(window, vcx, |app, _, _| app.git_log.clone())
}

fn set(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, i: usize, text: &str) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        app.git_inputs[i].update(cx, |s, cx| s.set_value(text, window, cx))
    });
}

fn first_url(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> String {
    act(window, vcx, |app, _, _| {
        app.ws()
            .and_then(|w| w.items.iter().find_map(|i| i.req().map(|r| r.url.clone())))
            .unwrap_or_default()
    })
}

#[gpui::test]
fn branches_are_listed_switched_and_diffed_from_the_dialog(cx: &mut TestAppContext) {
    let (root, clones) = remote_and_clones("ui-branches", 1);
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.data.settings.git_keychain = false;
        app.create_workspace("Shared", window, cx);
        app.create_request("Main", None, ReqProto::Http, window, cx);
        app.mutate_req(cx, |r| r.url = "https://main.test".into());
        app.open_git(window, cx);
    });
    set(window, &mut vcx, 0, &clones[0].to_string_lossy());
    set(window, &mut vcx, 1, "Base");
    assert!(run(window, &mut vcx, "commit").contains("Base"));
    run(window, &mut vcx, "push");

    // A branch with another URL.
    set(window, &mut vcx, 2, "feature");
    assert!(run(window, &mut vcx, "new-branch").contains("Now on feature"));
    act(window, &mut vcx, |app, window, cx| {
        app.mutate_req(cx, |r| r.url = "https://feature.test".into());
        app.load_request(window, cx);
    });

    // The diff shows the change, coloured line by line.
    let log = run(window, &mut vcx, "diff");
    assert!(log.contains("~ Request changed: Main"), "{log}");
    assert!(act(window, &mut vcx, |app, _, _| app
        .git_diff
        .as_ref()
        .is_some_and(|d| !d.text.is_empty())));
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("git-log").is_some());

    set(window, &mut vcx, 1, "Feature");
    run(window, &mut vcx, "commit");
    let log = run(window, &mut vcx, "branches");
    assert!(log.contains("On branch feature"), "{log}");
    frame(window, &mut vcx);
    click(window, &mut vcx, "git-branch-main");
    wait_for_git(window, &mut vcx);
    let log = act(window, &mut vcx, |app, _, _| app.git_log.clone());
    assert!(log.contains("Collection updated from the repository"), "{log}");
    assert_eq!(first_url(window, &mut vcx), "https://main.test");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app
            .git_branches
            .as_ref()
            .map(|b| b.current.clone()))
        .as_deref(),
        Some("main")
    );
    crate::test_util::remove_tree(&root);
}

#[gpui::test]
fn a_login_is_saved_and_its_token_cleared_from_the_dialog(cx: &mut TestAppContext) {
    let (root, clones) = remote_and_clones("ui-login", 1);
    let store = root.join("store");
    // Clear the machine's own helpers first (an empty value does that), so the real keychain is never written.
    sh(&clones[0], &["config", "credential.helper", ""]);
    sh(
        &clones[0],
        &[
            "config",
            "--add",
            "credential.helper",
            &format!("store --file={}", store.display().to_string().replace('\\', "/")),
        ],
    );
    sh(
        &clones[0],
        &["remote", "set-url", "origin", "https://git.example.com/team/repo.git"],
    );
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Login", window, cx);
        app.open_git(window, cx);
    });
    set(window, &mut vcx, 0, &clones[0].to_string_lossy());
    set(window, &mut vcx, 3, "me");
    set(window, &mut vcx, 4, "t0k");
    let log = run(window, &mut vcx, "save-login");
    assert!(log.contains("Saved the login for me on git.example.com"), "{log}");
    let token = act(window, &mut vcx, |app, _, cx| {
        app.git_inputs[4].read(cx).value().to_string()
    });
    assert!(token.is_empty(), "the token is not kept in the dialog");
    assert!(
        std::fs::read_to_string(&store)
            .unwrap()
            .contains("me:t0k@git.example.com")
    );

    // The keychain switch flips the setting.
    frame(window, &mut vcx);
    let before = act(window, &mut vcx, |app, _, _| app.data.settings.git_keychain);
    click(window, &mut vcx, "git-keychain");
    assert_ne!(
        act(window, &mut vcx, |app, _, _| app.data.settings.git_keychain),
        before
    );
    crate::test_util::remove_tree(&root);
}
