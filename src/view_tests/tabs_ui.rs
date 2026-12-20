//! The tab strip and the header bar: the plus menu, closing tabs, the environment menu, and the run, cookie and Git buttons.

use super::request_view::{click, click_menu};
use super::sending_paths::new_request;
use super::*;
use crate::app::Modal;
use crate::model::ReqProto;

const CLOSE: [&str; 1] = ["tab-close-0"];

#[gpui::test]
fn the_plus_menu_adds_requests_and_folders(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Tabs", window, cx)
    });
    frame(window, &mut vcx);
    click_menu(window, &mut vcx, "tab-plus", "HTTP Request");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(_))
    )));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "tab-plus", "Add folder to current collection");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(_))
    )));
    show_modal(window, &mut vcx, None);
}

#[gpui::test]
fn closing_a_tab_removes_it_from_the_strip(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let first = new_request(window, &mut vcx, "One", ReqProto::Http);
    let _second = new_request(window, &mut vcx, "Two", ReqProto::Http);
    frame(window, &mut vcx);
    let tabs = act(window, &mut vcx, |app, _, _| app.tabs.len());
    assert!(tabs >= 2, "two tabs are open, got {tabs}");
    click(window, &mut vcx, CLOSE[0]);
    let (after, still_open) = act(window, &mut vcx, {
        let first = first.clone();
        move |app, _, _| (app.tabs.len(), app.tabs.contains(&first))
    });
    assert_eq!(after, tabs - 1, "closing a tab shortens the strip");
    assert!(!still_open, "the closed tab is gone");
}

#[gpui::test]
fn the_environment_menu_manages_environments_and_clears_the_choice(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Envs", window, cx)
    });
    frame(window, &mut vcx);
    click_menu(window, &mut vcx, "env", "Manage Environments");
    assert!(act(window, &mut vcx, |app, _, _| matches!(app.modal, Some(Modal::Env))));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "env", "No Environment");
    assert!(act(window, &mut vcx, |app, _, _| app
        .ws()
        .is_some_and(|w| w.active_env.is_none())));
}

#[gpui::test]
fn the_run_cookie_and_git_buttons_open_their_dialogs(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Buttons", window, cx)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "cookies");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Cookies)
    )));
    show_modal(window, &mut vcx, None);
    click(window, &mut vcx, "git");
    assert!(act(window, &mut vcx, |app, _, _| matches!(app.modal, Some(Modal::Git))));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "tools", "Collection Runner");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Runner)
    )));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "tools", "Mock Server");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Mock)
    )));
    show_modal(window, &mut vcx, None);
    click_menu(window, &mut vcx, "tools", "Certificates");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Certs)
    )));
}

#[gpui::test]
fn the_environment_menu_lists_each_environment_and_picks_one(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Tabs env", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("ws").environments.push(crate::model::Environment {
            id: "env_pick".into(),
            name: "Picked".into(),
            data: "{}".into(),
            color: 0,
            private: false,
            parent: None,
        });
    });
    frame(window, &mut vcx);
    click_menu(window, &mut vcx, "env", "Picked");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app
            .ws()
            .and_then(|w| w.active_env.clone()))
        .as_deref(),
        Some("env_pick")
    );
}
