//! The collection runner: a row per request with its status and script test counts.

use super::*;
use crate::model::{Item, ItemKind, RequestData, new_id};

fn add_request(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, name: &str, url: &str, post: &str) {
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
fn rows(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext) -> Vec<(u16, usize, usize, Option<String>)> {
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
