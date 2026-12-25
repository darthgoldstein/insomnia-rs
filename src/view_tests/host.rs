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
