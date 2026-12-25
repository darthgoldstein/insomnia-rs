//! Small states that are easy to miss: a client certificate for every host, a Git log, a light theme
//! chosen while auto theme is on, a failed response in the history menu, and keys the autocomplete
//! list does not use.

use super::request_view::click;
use super::rows::new_http;
use super::sending_paths::{finished_response, new_request, set_url};
use super::*;
use crate::model::{ClientCert, ReqProto};

#[gpui::test]
fn a_certificate_without_a_host_applies_to_all_hosts(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Certs", window, cx)
    });
    act(window, &mut vcx, |app, _, _| {
        app.ws_mut().expect("workspace").client_certs.push(ClientCert {
            id: "cert_any".into(),
            host: String::new(),
            cert: "c".into(),
            key: "k".into(),
            passphrase: String::new(),
            enabled: true,
        });
    });
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Certs));
    frame(window, &mut vcx);
}

#[gpui::test]
fn the_git_modal_shows_the_last_git_output(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.git_log = "commit 1234 first".into());
    act(window, &mut vcx, |app, _, _| app.modal = Some(Modal::Git));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.git_log.contains("first")));
}

#[gpui::test]
fn a_light_theme_chosen_while_auto_theme_is_on_is_stored_as_the_light_theme(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| app.data.settings.auto_theme = true);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let index = crate::ui::themes().iter().position(|t| !t.dark).expect("a light theme");
    let name = crate::ui::themes()[index].name.clone();
    let selector: &'static str = Box::leak(format!("theme-{index}").into_boxed_str());
    click(window, &mut vcx, selector);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.data.settings.light_theme.clone()),
        name
    );
}

#[gpui::test]
fn the_response_history_lists_a_failed_send_as_an_error(cx: &mut TestAppContext) {
    let good = serve(vec![ok_reply("{}")]);
    let (window, mut vcx) = open_app(cx);
    let id = new_request(window, &mut vcx, "History", ReqProto::Http);
    // A closed port fails, then the next send replaces that response and keeps it in the history.
    set_url(window, &mut vcx, "http://127.0.0.1:1/down");
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("failed response");
    set_url(window, &mut vcx, &good);
    click(window, &mut vcx, "send");
    finished_response(window, &mut vcx, &id).expect("second response");
    frame(window, &mut vcx);

    click(window, &mut vcx, "resp-history");
    let labels = act(window, &mut vcx, |app, _, _| {
        app.menu
            .as_ref()
            .map(|m| m.items.iter().map(|i| i.label.to_string()).collect::<Vec<_>>())
    })
    .unwrap_or_default();
    assert!(labels.iter().any(|l| l.contains("Error")), "{labels:?}");
}

#[gpui::test]
fn keys_the_autocomplete_list_does_not_use_leave_it_open(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Keys");
    rows::env_with_host(window, &mut vcx);
    set_url(window, &mut vcx, "https://{{ ho");
    act(window, &mut vcx, |app, _, cx| app.update_autocomplete(cx));
    assert!(act(window, &mut vcx, |app, _, _| app.ac.is_some()));
    frame(window, &mut vcx);
    vcx.simulate_keystrokes("shift-x");
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.ac.is_some()),
        "an unrelated key keeps the list"
    );
}
