//! The authorisation tab: the auth kind menu, OAuth grant and API key placement menus, and the fields each kind shows.

use super::request_view::{MENU_ITEMS, click};
use super::rows::new_http;
use super::*;
use crate::app::ReqTab;
use crate::model::AuthKind;

fn open_auth_tab(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) {
    act(window, vcx, |app, _, _| app.req_tab = ReqTab::Auth);
    frame(window, vcx);
}

fn auth_of(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> crate::model::Auth {
    act(window, vcx, |app, _, _| {
        app.active_req().map(|r| r.auth.clone()).expect("request")
    })
}

#[gpui::test]
fn the_auth_kind_menu_switches_the_authorisation(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_auth_tab_request(cx);
    click(window, &mut vcx, "auth-kind");
    let index = AuthKind::ALL
        .iter()
        .position(|k| *k == AuthKind::Bearer)
        .expect("bearer");
    click(window, &mut vcx, MENU_ITEMS[index]);
    assert_eq!(auth_of(window, &mut vcx).kind, AuthKind::Bearer);
    let token = auth_of(window, &mut vcx);
    assert_eq!(token.c, "Bearer", "a bearer token goes in the Authorization header");
}

#[gpui::test]
fn choosing_api_key_defaults_to_a_header_and_the_placement_menu_moves_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_auth_tab_request(cx);
    click(window, &mut vcx, "auth-kind");
    let index = AuthKind::ALL
        .iter()
        .position(|k| *k == AuthKind::ApiKey)
        .expect("api key");
    click(window, &mut vcx, MENU_ITEMS[index]);
    assert_eq!(auth_of(window, &mut vcx).c, "header");
    click(window, &mut vcx, "apikey-in");
    click(window, &mut vcx, MENU_ITEMS[1]);
    assert_eq!(auth_of(window, &mut vcx).c, "query");
}

#[gpui::test]
fn the_oauth_grant_menu_picks_the_grant_and_its_fields(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_auth_tab_request(cx);
    act(window, &mut vcx, |app, _, cx| {
        app.mutate_req(cx, |r| r.auth.kind = AuthKind::OAuth2)
    });
    frame(window, &mut vcx);
    click(window, &mut vcx, "oauth-grant");
    click(window, &mut vcx, MENU_ITEMS[2]);
    assert_eq!(auth_of(window, &mut vcx).g, "password");
    click(window, &mut vcx, "oauth-grant");
    click(window, &mut vcx, MENU_ITEMS[1]);
    assert_eq!(auth_of(window, &mut vcx).g, "authorization_code");
    click(window, &mut vcx, "oauth-grant");
    click(window, &mut vcx, MENU_ITEMS[0]);
    assert_eq!(auth_of(window, &mut vcx).g, "client_credentials");
}

#[gpui::test]
fn each_auth_kind_draws_its_fields_without_error(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_auth_tab_request(cx);
    for kind in AuthKind::ALL {
        act(window, &mut vcx, move |app, _, cx| {
            app.mutate_req(cx, move |r| r.auth.kind = kind)
        });
        frame(window, &mut vcx);
    }
    for grant in ["password", "authorization_code", "client_credentials"] {
        act(window, &mut vcx, move |app, _, cx| {
            app.mutate_req(cx, move |r| {
                r.auth.kind = AuthKind::OAuth2;
                r.auth.g = grant.into();
            })
        });
        frame(window, &mut vcx);
    }
}

fn open_auth_tab_request(cx: &mut TestAppContext) -> (WindowHandle<Rustomnia>, VisualTestContext) {
    let (window, mut vcx) = open_app(cx);
    new_http(window, &mut vcx, "Authorised");
    open_auth_tab(window, &mut vcx);
    (window, vcx)
}
