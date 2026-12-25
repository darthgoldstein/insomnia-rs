//! Focusing each text input and editor. Focus and blur events reach the same subscriptions as edits,
//! and must be ignored by them.

use super::inputs::{focus_editor, focus_input};
use super::sending_paths::new_request;
use super::*;
use crate::model::ReqProto;

#[gpui::test]
fn focusing_every_input_leaves_the_request_unchanged(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    new_request(window, &mut vcx, "Focus", ReqProto::Http);
    let before = act(window, &mut vcx, |app, _, _| {
        app.active_req().cloned().map(|r| format!("{r:?}"))
    });

    focus_input(window, &mut vcx, |app| app.url.clone());
    for pick in [
        |app: &Rustomnia| app.auth_a.clone(),
        |app: &Rustomnia| app.auth_b.clone(),
        |app: &Rustomnia| app.auth_c.clone(),
        |app: &Rustomnia| app.auth_d.clone(),
        |app: &Rustomnia| app.auth_e.clone(),
        |app: &Rustomnia| app.auth_f.clone(),
    ] {
        focus_input(window, &mut vcx, pick);
    }
    focus_input(window, &mut vcx, |app| app.resp_filter.clone());
    focus_input(window, &mut vcx, |app| app.grpc_input.clone());
    focus_input(window, &mut vcx, |app| app.proxy_input.clone());
    focus_input(window, &mut vcx, |app| app.noproxy_input.clone());
    focus_input(window, &mut vcx, |app| app.modal_input.clone());
    focus_input(window, &mut vcx, |app| app.cert_inputs[0].clone());
    focus_input(window, &mut vcx, |app| app.blanks[0].value.clone());
    focus_input(window, &mut vcx, |app| app.blanks[2].name.clone());
    for pick in [
        |app: &Rustomnia| app.body.clone(),
        |app: &Rustomnia| app.gql_vars.clone(),
        |app: &Rustomnia| app.docs.clone(),
        |app: &Rustomnia| app.pre_script.clone(),
        |app: &Rustomnia| app.post_script.clone(),
        |app: &Rustomnia| app.bulk_editor.clone(),
    ] {
        focus_editor(window, &mut vcx, pick);
    }

    let after = act(window, &mut vcx, |app, _, _| {
        app.active_req().cloned().map(|r| format!("{r:?}"))
    });
    assert_eq!(before, after);
}
