//! The request tabs: each tab button, the script editor switch, and importing query parameters from
//! the URL.

use super::request_view::click;
use super::sending_paths::{new_request, set_url};
use super::*;
use crate::app::ReqTab;
use crate::model::ReqProto;

fn tab_of(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> ReqTab {
    act(window, vcx, |app, _, _| app.req_tab)
}

#[gpui::test]
fn each_request_tab_button_opens_its_tab(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Tabs", ReqProto::Http);
    frame(window, &mut vcx);
    for (button, tab) in [
        ("t-body", ReqTab::Body),
        ("t-auth", ReqTab::Auth),
        ("t-docs", ReqTab::Docs),
        ("t-params", ReqTab::Query),
    ] {
        click(window, &mut vcx, button);
        assert_eq!(tab_of(window, &mut vcx), tab, "{button}");
        frame(window, &mut vcx);
    }
}

#[gpui::test]
fn the_script_tab_switches_between_pre_request_and_after_response(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Scripts", ReqProto::Http);
    act(window, &mut vcx, |app, _, _| app.req_tab = ReqTab::Scripts);
    frame(window, &mut vcx);
    click(window, &mut vcx, "sc-post");
    assert!(act(window, &mut vcx, |app, _, _| app.script_post));
    frame(window, &mut vcx);
    click(window, &mut vcx, "sc-pre");
    assert!(!act(window, &mut vcx, |app, _, _| app.script_post));
    frame(window, &mut vcx);
}

#[gpui::test]
fn import_from_url_adds_the_query_string_as_parameters(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Query import", ReqProto::Http);
    let url = "http://api.test/items?page=2&sort=asc";
    set_url(window, &mut vcx, url);
    act(window, &mut vcx, move |app, _, cx| {
        app.mutate_req(cx, |r| r.url = url.into())
    });
    act(window, &mut vcx, |app, _, _| app.req_tab = ReqTab::Query);
    frame(window, &mut vcx);
    click(window, &mut vcx, "import-url");
    let params = act(window, &mut vcx, |app, _, _| {
        app.active_req().map(|r| {
            r.params
                .iter()
                .map(|p| (p.name.clone(), p.value.clone()))
                .collect::<Vec<_>>()
        })
    })
    .unwrap_or_default();
    assert_eq!(
        params,
        vec![
            ("page".to_string(), "2".to_string()),
            ("sort".to_string(), "asc".to_string())
        ]
    );
}
