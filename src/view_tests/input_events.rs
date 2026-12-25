//! Events from the text inputs that the app does not act on, and the light theme at startup.
//! Each input is sent a focus or blur, which the subscriptions must ignore, and the response
//! filter is sent a change, which must redraw the response.

use super::*;
use gpui::Entity;
use gpui_component::input::{EditorState, InputEvent, InputState};

#[gpui::test]
fn the_inputs_ignore_focus_and_blur_events(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, cx| {
        let inputs: Vec<Entity<InputState>> = [
            app.url.clone(),
            app.auth_a.clone(),
            app.resp_filter.clone(),
            app.grpc_input.clone(),
            app.modal_input.clone(),
            app.proxy_input.clone(),
            app.noproxy_input.clone(),
            app.dash_filter.clone(),
            app.filter.clone(),
        ]
        .into_iter()
        .chain(app.cert_inputs.iter().cloned())
        .chain(app.blanks.iter().flat_map(|b| [b.name.clone(), b.value.clone()]))
        .collect();
        for e in &inputs {
            e.update(cx, |_, cx| cx.emit(InputEvent::Focus));
            e.update(cx, |_, cx| cx.emit(InputEvent::Blur));
        }
        let editors: Vec<Entity<EditorState>> = [
            app.body.clone(),
            app.gql_vars.clone(),
            app.docs.clone(),
            app.pre_script.clone(),
            app.post_script.clone(),
            app.bulk_editor.clone(),
            app.modal_editor.clone(),
        ]
        .into();
        for e in &editors {
            e.update(cx, |_, cx| cx.emit(InputEvent::Focus));
        }
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.sending.is_empty()));
}

#[gpui::test]
fn a_change_in_the_response_filter_redraws_the_response(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.resp_filter
            .update(cx, |s, cx| s.set_value("abc".to_string(), window, cx));
        app.resp_filter.update(cx, |_, cx| cx.emit(InputEvent::Change));
    });
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |app, _, cx| app
            .resp_filter
            .read(cx)
            .value()
            .to_string()),
        "abc"
    );
}

#[gpui::test]
fn a_light_theme_saved_in_the_settings_is_used_at_startup(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, _, _| {
        app.data.settings.auto_theme = false;
        app.data.settings.theme = "default-light".into();
        app.data.save();
    });
    let second = cx.add_window(Rustomnia::new);
    let dark = second.update(cx, |app, _, _| app.pal.dark).expect("window");
    assert!(!dark, "the saved light theme is used at startup");
}
