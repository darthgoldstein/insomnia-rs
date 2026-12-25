//! The collection runner: a row per request with its status and script test counts.

use super::request_view::click;
use super::*;
use crate::model::{Item, ItemKind, RequestData, new_id};

fn add_request(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, name: &str, url: &str, post: &str) {
    let (name, url, post) = (name.to_string(), url.to_string(), post.to_string());
    act(window, vcx, move |app, _, _| {
        let w = app.ws_mut().expect("workspace");
        let rd = RequestData {
            url,
            post_script: post,
            ..Default::default()
        };
        w.items.push(Item {
            id: new_id("req"),
            parent: None,
            name,
            expanded: true,
            kind: ItemKind::Request(Box::new(rd)),
        });
    });
}

/// (status, passed tests, failed tests, error) for every row the runner has produced.
fn rows(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> Vec<(u16, usize, usize, Option<String>)> {
    act(window, vcx, |app, _, _| {
        app.runner
            .iter()
            .map(|r| (r.status, r.pass, r.fail, r.error.clone()))
            .collect()
    })
}

#[gpui::test]
fn the_runner_lists_each_request_with_its_status_and_test_counts(cx: &mut TestAppContext) {
    let ok = serve(vec![ok_reply("{}")]);
    let also_ok = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Runner", window, cx)
    });
    add_request(
        window,
        &mut vcx,
        "Passing",
        &ok,
        "insomnia.test('passes', () => insomnia.expect(1).to.equal(1));",
    );
    add_request(
        window,
        &mut vcx,
        "Failing",
        &also_ok,
        "insomnia.test('fails', () => insomnia.expect(1).to.equal(2));",
    );
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    wait_for(window, &mut vcx, |app| !app.runner_running);
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Runner));
    frame(window, &mut vcx);

    let rows = rows(window, &mut vcx);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].0, 200, "{rows:?}");
    assert_eq!((rows[0].1, rows[0].2), (1, 0), "{rows:?}");
    assert_eq!((rows[1].1, rows[1].2), (0, 1), "{rows:?}");
}

/// A server that answers every request with 200 and remembers each request's path.
fn recording_server() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let seen = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().expect("addr");
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut chunk = [0u8; 4096];
            let n = stream.read(&mut chunk).unwrap_or(0);
            let head = String::from_utf8_lossy(&chunk[..n]).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
            log.lock().unwrap().push(path);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    (format!("http://{addr}"), seen)
}

fn set_runner(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, i: usize, text: &str) {
    let text = text.to_string();
    act(window, vcx, move |app, window, cx| {
        app.runner_inputs[i].update(cx, |s, cx| s.set_value(text, window, cx))
    });
}

#[gpui::test]
fn each_data_file_row_runs_as_one_iteration_with_its_variables(cx: &mut TestAppContext) {
    let (base, seen) = recording_server();
    let data = std::env::temp_dir().join(format!("rustomnia-runner-data-{}.csv", std::process::id()));
    std::fs::write(&data, "user,id\nann,1\nbo,2\n").unwrap();
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Data", window, cx)
    });
    add_request(
        window,
        &mut vcx,
        "User",
        &format!("{base}/users/{{{{ user }}}}"),
        "insomnia.test('answers', () => insomnia.expect(insomnia.response.code).to.equal(200));",
    );
    add_request(window, &mut vcx, "Item", &format!("{base}/items/{{{{ id }}}}"), "");
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::OpenRunner, window, cx)
    });
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.runner.is_empty()),
        "opening shows the settings first"
    );
    let path = data.display().to_string();
    act(window, &mut vcx, move |app, window, cx| {
        app.runner_use_data_file(path, window, cx)
    });
    assert_eq!(
        act(window, &mut vcx, |app, _, cx| app.runner_inputs[0]
            .read(cx)
            .value()
            .to_string()),
        "2",
        "the iteration count follows the rows"
    );
    set_runner(window, &mut vcx, 1, "20");
    click(window, &mut vcx, "run-again");
    assert!(wait_for(window, &mut vcx, |app| !app.runner_running && app.runner.len() == 4));
    assert_eq!(
        *seen.lock().unwrap(),
        ["/users/ann", "/items/1", "/users/bo", "/items/2"]
    );
    let iterations: Vec<usize> = act(window, &mut vcx, |app, _, _| {
        app.runner.iter().map(|r| r.iteration).collect()
    });
    assert_eq!(iterations, [0, 0, 1, 1]);
    assert!(
        act(window, &mut vcx, |app, _, _| app.runner_data.is_none()),
        "the data is gone after the run"
    );

    // A row's details list its tests.
    frame(window, &mut vcx);
    click(window, &mut vcx, "run-row-0");
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("run-details-0").is_some());
    let tests = act(window, &mut vcx, |app, _, _| app.runner[0].tests.clone());
    assert_eq!(tests, [(true, "answers".to_string())]);
    click(window, &mut vcx, "run-row-0");
    assert_eq!(act(window, &mut vcx, |app, _, _| app.runner_open), None);
    let _ = std::fs::remove_file(data);
}

#[gpui::test]
fn bad_runner_settings_are_refused_and_a_run_can_be_stopped(cx: &mut TestAppContext) {
    let (base, _seen) = recording_server();
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Settings", window, cx)
    });
    add_request(window, &mut vcx, "One", &base, "");
    let toast_after = |window, vcx: &mut VisualTestContext| {
        act(window, vcx, |app, window, cx| {
            app.toast = None;
            app.run_all(window, cx);
        });
        act(window, vcx, |app, _, _| app.toast.clone()).unwrap_or_default()
    };
    set_runner(window, &mut vcx, 0, "0");
    assert!(toast_after(window, &mut vcx).contains("Iterations must be"));
    set_runner(window, &mut vcx, 0, "2");
    set_runner(window, &mut vcx, 1, "lots");
    assert!(toast_after(window, &mut vcx).contains("The delay must be"));
    set_runner(window, &mut vcx, 1, "");
    set_runner(window, &mut vcx, 2, "/nonexistent/data.csv");
    assert!(toast_after(window, &mut vcx).contains("Could not read the data file"));
    let empty = std::env::temp_dir().join(format!("rustomnia-runner-empty-{}.json", std::process::id()));
    std::fs::write(&empty, "[]").unwrap();
    let path = empty.display().to_string();
    set_runner(window, &mut vcx, 2, &path);
    assert!(toast_after(window, &mut vcx).contains("has no rows"));
    act(window, &mut vcx, move |app, window, cx| {
        app.runner_use_data_file(path, window, cx)
    });
    assert!(
        act(window, &mut vcx, |app, _, _| app.toast.clone())
            .unwrap_or_default()
            .contains("no rows")
    );
    act(window, &mut vcx, |app, window, cx| {
        app.runner_use_data_file("/nonexistent/x.csv".into(), window, cx)
    });

    // A long delay leaves time to stop the run after its first request.
    set_runner(window, &mut vcx, 2, "");
    set_runner(window, &mut vcx, 1, "60000");
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Runner));
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    assert!(wait_for(window, &mut vcx, |app| app.runner.len() == 1));
    frame(window, &mut vcx);
    click(window, &mut vcx, "run-stop");
    assert!(act(window, &mut vcx, |app, _, _| !app.runner_running
        && app.runner.len() == 1));
    let _ = std::fs::remove_file(empty);
}

#[gpui::test]
fn choosing_a_data_file_sets_the_iterations(cx: &mut TestAppContext) {
    let data = std::env::temp_dir().join(format!("rustomnia-runner-pick-{}.json", std::process::id()));
    std::fs::write(&data, r#"[{"a": 1}, {"a": 2}, {"a": 3}]"#).unwrap();
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Pick", window, cx)
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Runner));
    frame(window, &mut vcx);
    click(window, &mut vcx, "run-pick-data");
    let picked = data.clone();
    vcx.simulate_path_prompt_response(move |_| Some(vec![picked]));
    frame(window, &mut vcx);
    let (path, iterations) = act(window, &mut vcx, |app, _, cx| {
        (
            app.runner_inputs[2].read(cx).value().to_string(),
            app.runner_inputs[0].read(cx).value().to_string(),
        )
    });
    assert_eq!((path, iterations), (data.display().to_string(), "3".to_string()));
    let _ = std::fs::remove_file(data);
}

#[gpui::test]
fn a_failed_request_shows_its_error_in_the_details(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Errors", window, cx)
    });
    add_request(
        window,
        &mut vcx,
        "Down",
        "http://127.0.0.1:1/x",
        "insomnia.test('never', () => insomnia.expect(1).to.equal(2));",
    );
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Runner));
    act(window, &mut vcx, |app, window, cx| app.run_all(window, cx));
    assert!(wait_for(window, &mut vcx, |app| !app.runner_running && app.runner.len() == 1));
    frame(window, &mut vcx);
    click(window, &mut vcx, "run-row-0");
    frame(window, &mut vcx);
    assert!(vcx.debug_bounds("run-details-0").is_some());
    assert!(act(window, &mut vcx, |app, _, _| app.runner[0].error.is_some()));
}
