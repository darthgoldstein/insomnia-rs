use super::*;

#[gpui::test]
fn sending_showing_and_running_requests(cx: &mut TestAppContext) {
    use crate::model::ReqProto;
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Network", window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.create_request("Get", None, ReqProto::Http, window, cx)
    });
    frame(window, &mut vcx);
    let base = serve(vec![
        ok_reply("{\"ok\":true}"),
        ok_reply("{\"ok\":2}"),
        ok_reply("{\"ok\":3}"),
    ]);

    // no URL yet: send reports it instead of sending
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    act(window, &mut vcx, |app, window, cx| {
        app.url
            .update(cx, |s, cx| s.set_value(format!("{base}/hello"), window, cx));
    });
    frame(window, &mut vcx);
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    assert!(
        wait_for(window, &mut vcx, |app| !app.responses.is_empty()),
        "response arrives"
    );

    act(window, &mut vcx, |app, window, cx| app.show_response(window, cx));
    act(window, &mut vcx, |app, _, _| app.resp_raw = true);
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::PrettifyBody, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::CopyResponse, window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::ShowHistory(0), window, cx)
    });
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::SetPreview(false), window, cx)
    });
    frame(window, &mut vcx);

    // the runner sends every HTTP request in the workspace
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    assert!(wait_for(window, &mut vcx, |app| !app.runner_running), "runner finishes");

    // repeat schedules a long timer; cancelling it covers the stop path
    act(window, &mut vcx, |app, window, cx| app.start_repeat(3600, window, cx));
    act(window, &mut vcx, |app, _, cx| app.cancel_send(cx));
    act(window, &mut vcx, |app, window, cx| app.send_after(3600, window, cx));
    act(window, &mut vcx, |app, window, cx| app.send(window, cx));
    frame(window, &mut vcx);
}
