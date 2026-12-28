use super::*;

#[gpui::test]
fn operating_system_calls_go_through_the_host(cx: &mut TestAppContext) {
    use crate::app::MenuAction;
    use crate::platform::testing::Recorder;
    use std::sync::Arc;

    let (window, mut vcx) = open_app(cx);
    let recorder = Arc::new(Recorder::default());
    act(window, &mut vcx, |app, window, cx| {
        app.host = recorder.clone();
        app.create_workspace("Repo", window, cx);
        let dir = std::env::temp_dir().display().to_string();
        app.git_inputs[0].update(cx, |s, cx| s.set_value(dir, window, cx));
        app.run_action(MenuAction::PluginsOpen, window, cx);
        app.git_run("pull", window, cx);
    });
    vcx.run_until_parked();
    let calls = recorder.calls();
    assert!(
        calls.iter().any(|c| c.starts_with("open ") && c.contains("plugins")),
        "{calls:?}"
    );
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("run git ") && c.contains("pull --no-rebase --no-edit in ")),
        "{calls:?}"
    );
}

#[gpui::test]
fn a_newer_release_is_named_in_the_status_bar_and_opens_its_page(cx: &mut TestAppContext) {
    use super::request_view::click;
    use crate::platform::testing::Recorder;
    use std::sync::Arc;

    let (window, mut vcx) = open_app(cx);
    let recorder = Arc::new(Recorder::default());
    let url = serve(vec![ok_reply(r#"[{"tag_name":"v99.0.0","prerelease":true}]"#)]);
    act(window, &mut vcx, |app, _, cx| {
        app.host = recorder.clone();
        app.data.settings.check_updates = false;
        app.check_for_updates(&url, cx);
    });
    vcx.run_until_parked();
    assert!(
        vcx.debug_bounds("status-update").is_none(),
        "nothing is asked when turned off"
    );

    act(window, &mut vcx, |app, _, cx| {
        app.data.settings.check_updates = true;
        app.check_for_updates(&url, cx);
    });
    assert!(wait_for(window, &mut vcx, |app| app.newer_version.is_some()));
    click(window, &mut vcx, "status-update");
    assert_eq!(
        recorder.calls(),
        ["browse https://github.com/darthgoldstein/insomnia-rs/releases/tag/v99.0.0"]
    );
}
