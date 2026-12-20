//! The settings dialog: flag switches, numeric steppers, the appearance switches and the theme grid.

use super::request_view::click;
use super::*;
use crate::model::Settings;
use gpui::{Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, point, px};

/// Scrolls the settings body until `selector` sits inside its visible area, then clicks it.
fn reveal_and_click(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, selector: &'static str) {
    for _ in 0..200 {
        let bounds = vcx.debug_bounds(selector).expect("the element is drawn");
        let body = vcx.debug_bounds("settings-body").expect("settings body is drawn");
        if bounds.top() >= body.top() && bounds.bottom() <= body.bottom() {
            break;
        }
        let dy = if bounds.bottom() > body.bottom() { -60. } else { 60. };
        vcx.simulate_event(ScrollEvent {
            position: body.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        frame(window, vcx);
    }
    click(window, vcx, selector);
}

fn flag(window: WindowHandle<Insomnia>, vcx: &mut VisualTestContext, pick: fn(&Settings) -> bool) -> bool {
    act(window, vcx, move |app, _, _| pick(&app.data.settings))
}

#[gpui::test]
fn the_flag_switches_toggle_their_settings(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let cases: [(&'static str, fn(&Settings) -> bool); 5] = [
        ("s-redir", |s| s.follow_redirects),
        ("s-ssl", |s| s.validate_ssl),
        ("s-sendc", |s| s.send_cookies),
        ("s-storec", |s| s.store_cookies),
        ("s-layout", |s| s.horizontal_layout),
    ];
    for (id, pick) in cases {
        let before = flag(window, &mut vcx, pick);
        reveal_and_click(window, &mut vcx, id);
        assert_ne!(flag(window, &mut vcx, pick), before, "{id} toggles");
        reveal_and_click(window, &mut vcx, id);
        assert_eq!(flag(window, &mut vcx, pick), before, "{id} toggles back");
    }
}

#[gpui::test]
fn the_steppers_move_by_their_step_within_bounds(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let timeout = |window, vcx: &mut VisualTestContext| act(window, vcx, |app, _, _| app.data.settings.timeout_secs);
    let start = timeout(window, &mut vcx);
    reveal_and_click(window, &mut vcx, "s-t+");
    let up = timeout(window, &mut vcx);
    assert!(up > start, "+ raises the timeout");
    reveal_and_click(window, &mut vcx, "s-t-");
    assert_eq!(timeout(window, &mut vcx), start, "- lowers it back");
    let redirects = |window, vcx: &mut VisualTestContext| act(window, vcx, |app, _, _| app.data.settings.max_redirects);
    let r0 = redirects(window, &mut vcx);
    reveal_and_click(window, &mut vcx, "s-r+");
    reveal_and_click(window, &mut vcx, "s-r-");
    assert_eq!(redirects(window, &mut vcx), r0);
}

#[gpui::test]
fn the_appearance_switches_and_theme_grid_choose_themes(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    // With sync off, the grid sets the single theme.
    reveal_and_click(window, &mut vcx, "s-auto");
    reveal_and_click(window, &mut vcx, "s-auto");
    reveal_and_click(window, &mut vcx, "theme-1");
    let chosen = act(window, &mut vcx, |app, _, _| app.data.settings.theme.clone());
    assert_eq!(chosen, crate::ui::themes()[1].name);
    // Turning the dark switch on forces sync off and flips the mode.
    let dark = act(window, &mut vcx, |app, _, _| app.data.settings.dark);
    reveal_and_click(window, &mut vcx, "s-dark");
    assert_ne!(act(window, &mut vcx, |app, _, _| app.data.settings.dark), dark);
    // With sync on, the grid chooses the dark or light slot by the theme's own mode.
    reveal_and_click(window, &mut vcx, "s-auto");
    assert!(act(window, &mut vcx, |app, _, _| app.data.settings.auto_theme));
    reveal_and_click(window, &mut vcx, "theme-0");
    let slot = act(window, &mut vcx, |app, _, _| {
        (
            app.data.settings.dark_theme.clone(),
            app.data.settings.light_theme.clone(),
        )
    });
    assert!(!slot.0.is_empty() && !slot.1.is_empty());
}

#[gpui::test]
fn the_theme_follows_the_system_appearance_only_while_auto_is_on(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, w, cx| {
        app.data.settings.auto_theme = true;
        app.on_system_appearance(w, cx);
    });
    let dark = act(window, &mut vcx, |app, _, _| app.pal.dark);
    assert!(!dark, "the test window reports a light system appearance");

    act(window, &mut vcx, |app, w, cx| {
        app.data.settings.auto_theme = false;
        app.data.settings.theme = "Dark".into();
        app.on_system_appearance(w, cx);
    });
    let pal_after = act(window, &mut vcx, |app, _, _| app.pal.dark);
    assert!(!pal_after, "with auto theme off the system change is ignored");
}

#[gpui::test]
fn the_zoom_stepper_scales_the_interface_and_back(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let rem = |window, vcx: &mut VisualTestContext| act(window, vcx, |_, w, _| f32::from(w.rem_size()));
    assert!((rem(window, &mut vcx) - 16.).abs() < 1e-3);
    click(window, &mut vcx, "s-z+");
    let scale = act(window, &mut vcx, |app, _, _| app.data.settings.ui_scale);
    assert!((scale - 1.1).abs() < 1e-4, "{scale}");
    assert!(
        (rem(window, &mut vcx) - 17.6).abs() < 1e-3,
        "the window follows the zoom"
    );
    click(window, &mut vcx, "s-z-");
    assert!((rem(window, &mut vcx) - 16.).abs() < 1e-3, "back to 100%");
}
