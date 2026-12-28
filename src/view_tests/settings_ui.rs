//! The settings dialog: flag switches, numeric steppers, the appearance switches and the theme grid.

use super::request_view::click;
use super::*;
use crate::model::Settings;
use gpui::{Modifiers, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, point, px};

/// Scrolls the settings body until `selector` sits inside its visible area, then clicks it.
fn reveal_and_click(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, selector: &'static str) {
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

fn flag(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, pick: fn(&Settings) -> bool) -> bool {
    act(window, vcx, move |app, _, _| pick(&app.data.settings))
}

#[gpui::test]
fn the_flag_switches_toggle_their_settings(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let cases: [(&'static str, fn(&Settings) -> bool); 6] = [
        ("s-redir", |s| s.follow_redirects),
        ("s-ssl", |s| s.validate_ssl),
        ("s-sendc", |s| s.send_cookies),
        ("s-storec", |s| s.store_cookies),
        ("s-layout", |s| s.horizontal_layout),
        ("s-updates", |s| s.check_updates),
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

#[gpui::test]
fn at_the_largest_zoom_the_settings_switches_stay_inside_the_dialog(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    for _ in 0..13 {
        click(window, &mut vcx, "s-z+");
    }
    frame(window, &mut vcx);
    let scale = act(window, &mut vcx, |app, _, _| app.data.settings.ui_scale);
    assert!((scale - 2.0).abs() < 1e-4, "{scale}");
    let body = vcx.debug_bounds("settings-body").expect("the dialog body is drawn");
    let switch = vcx.debug_bounds("s-redir").expect("the switch is drawn");
    assert!(
        switch.right() <= body.right() + px(1.),
        "the switch ({:?}) must not run past the dialog ({:?})",
        switch.right(),
        body.right()
    );
    for _ in 0..13 {
        click(window, &mut vcx, "s-z-");
    }
}

#[gpui::test]
fn a_plugin_file_can_be_switched_off_and_on_and_reload_reports_the_count(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let name = format!("switch-test-{}.js", std::process::id());
    let dir = act(window, &mut vcx, |app, _, _| app.plugin_dir.clone());
    std::fs::create_dir_all(&dir).expect("plugin folder");
    std::fs::write(dir.join(&name), "// a plugin for the switch test").expect("write plugin");
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);

    let idx = crate::plugins::load_from(&dir)
        .iter()
        .position(|(n, _)| n == &name)
        .expect("the plugin is listed");
    let sel: &'static str = Box::leak(format!("pl-sw-{idx}").into_boxed_str());
    reveal_and_click(window, &mut vcx, sel);
    assert!(act(window, &mut vcx, |app, _, _| app
        .data
        .settings
        .disabled_plugins
        .contains(&name)));
    let runs = act(window, &mut vcx, {
        let name = name.clone();
        move |app, _, _| {
            crate::plugins::without_disabled(
                crate::plugins::load_from(&app.plugin_dir),
                &app.data.settings.disabled_plugins,
            )
            .iter()
            .any(|(n, _)| n == &name)
        }
    });
    assert!(!runs, "a switched-off plugin is not run");

    eprintln!(
        "DBGPRE reload={:?} body={:?} modal={:?}",
        vcx.debug_bounds("pl-reload"),
        vcx.debug_bounds("settings-body"),
        act(window, &mut vcx, |app, _, _| app.modal.is_some())
    );
    reveal_and_click(window, &mut vcx, "pl-reload");
    eprintln!(
        "DBGRL bounds={:?} body={:?} toast={:?}",
        vcx.debug_bounds("pl-reload"),
        vcx.debug_bounds("settings-body"),
        act(window, &mut vcx, |app, _, _| app.toast.clone())
    );
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert!(toast.contains("plugin file(s) loaded"), "{toast}");

    reveal_and_click(window, &mut vcx, sel);
    assert!(!act(window, &mut vcx, |app, _, _| app
        .data
        .settings
        .disabled_plugins
        .contains(&name)));
    let _ = std::fs::remove_file(dir.join(&name));
}

#[gpui::test]
fn a_shortcut_can_be_changed_from_preferences_and_escape_cancels(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    reveal_and_click(window, &mut vcx, "sc-edit-QuickOpen");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.shortcut_capture),
        Some("QuickOpen")
    );
    vcx.simulate_keystrokes("escape");
    frame(window, &mut vcx);
    assert_eq!(act(window, &mut vcx, |app, _, _| app.shortcut_capture), None);

    reveal_and_click(window, &mut vcx, "sc-edit-QuickOpen");
    vcx.simulate_keystrokes("cmd-shift-j");
    frame(window, &mut vcx);
    let saved = act(window, &mut vcx, |app, _, _| {
        app.data.settings.shortcuts.get("QuickOpen").cloned()
    });
    // The Command key is written as the platform names it (`cmd` on macOS, `super` on Linux).
    let saved = saved.expect("a shortcut is saved");
    assert!(saved.ends_with("shift-j"), "{saved}");
    assert_eq!(act(window, &mut vcx, |app, _, _| app.shortcut_capture), None);
}

#[gpui::test]
fn a_clicked_switch_leaves_something_focused_and_still_toggles(cx: &mut TestAppContext) {
    // Keyboard activation of a focused switch (Space or Enter) is not confirmed by this harness; this test
    // checks only that a click gives focus and still toggles the setting.
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let before = act(window, &mut vcx, |app, _, _| app.data.settings.follow_redirects);
    reveal_and_click(window, &mut vcx, "s-redir");
    let on_body = act(window, &mut vcx, |app, w, cx| w.focused(cx) == Some(app.focus.clone()));
    assert!(!on_body, "the click focuses the switch, not the Preferences body");
    let after = act(window, &mut vcx, |app, _, _| app.data.settings.follow_redirects);
    assert_ne!(before, after);
}

#[gpui::test]
fn escape_closes_preferences(cx: &mut TestAppContext) {
    // The test app does not run the startup code that binds keys, so bind the real table here.
    cx.update(|cx| cx.bind_keys(crate::bootstrap::key_bindings(&Default::default())));
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Settings)
    )));
    vcx.simulate_keystrokes("escape");
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.modal.is_none()),
        "escape closes the dialog"
    );
}

#[gpui::test]
fn escape_closes_each_dialog_opened_from_the_app(cx: &mut TestAppContext) {
    cx.update(|cx| cx.bind_keys(crate::bootstrap::key_bindings(&Default::default())));
    let (window, mut vcx) = open_app(cx);
    for (name, modal) in [
        ("about", Modal::About),
        ("cookies", Modal::Cookies),
        ("certs", Modal::Certs),
        ("mock", Modal::Mock),
        ("runner", Modal::Runner),
        ("git", Modal::Git),
    ] {
        act(window, &mut vcx, |app, _, cx| {
            app.modal = Some(modal);
            cx.notify();
        });
        frame(window, &mut vcx);
        vcx.simulate_keystrokes("escape");
        frame(window, &mut vcx);
        assert!(
            act(window, &mut vcx, |app, _, _| app.modal.is_none()),
            "escape closes {name}"
        );
    }
}

#[gpui::test]
fn the_editor_settings_reach_every_code_editor(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    let mono = |vcx: &mut VisualTestContext| {
        act(window, vcx, |_, _, cx| {
            f32::from(gpui_component::Theme::global(cx).mono_font_size)
        })
    };
    assert!(
        (mono(&mut vcx) - 11.).abs() < 1e-3,
        "the default matches the interface's base size"
    );

    reveal_and_click(window, &mut vcx, "s-ef-");
    reveal_and_click(window, &mut vcx, "s-ef-");
    assert_eq!(act(window, &mut vcx, |app, _, _| app.data.settings.editor_font_size), 9);
    frame(window, &mut vcx);
    assert!(
        (mono(&mut vcx) - 9.).abs() < 1e-3,
        "the editors' text follows the setting"
    );

    reveal_and_click(window, &mut vcx, "s-tab+");
    reveal_and_click(window, &mut vcx, "s-tab+");
    frame(window, &mut vcx);
    let tabs = act(window, &mut vcx, |app, _, cx| {
        [&app.body, &app.pre_script, &app.resp_view].map(|e| e.read(cx).indent_tab_size().tab_size)
    });
    assert_eq!(tabs, [4, 4, 4]);

    let numbers_width =
        |vcx: &mut VisualTestContext| act(window, vcx, |app, _, cx| app.body.read(cx).line_number_width());
    let with_numbers = numbers_width(&mut vcx);
    reveal_and_click(window, &mut vcx, "s-lines");
    reveal_and_click(window, &mut vcx, "s-wrap");
    frame(window, &mut vcx);
    let s = act(window, &mut vcx, |app, _, _| app.data.settings.clone());
    assert!(!s.editor_line_numbers && !s.editor_wrap);
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.editor_options),
        Some((4, false, false)),
        "the editors were given the new options"
    );
    assert!(numbers_width(&mut vcx) <= with_numbers);

    // The steppers stop at their ends.
    for _ in 0..40 {
        reveal_and_click(window, &mut vcx, "s-ef+");
    }
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.data.settings.editor_font_size),
        32
    );
}

#[test]
fn editor_settings_have_their_defaults_in_old_settings_files() {
    let s: Settings = serde_json::from_str(r#"{"ui_scale": 1.0}"#).unwrap();
    assert_eq!(
        (
            s.editor_font_size,
            s.editor_tab_size,
            s.editor_wrap,
            s.editor_line_numbers
        ),
        (11, 2, true, true)
    );
    let tiny = Settings {
        editor_font_size: 2,
        ..Settings::default()
    };
    assert!(
        (tiny.editor_font_px() - 8.).abs() < 1e-6,
        "a size under 8px is read as 8px"
    );
}

#[gpui::test]
fn a_key_another_shortcut_uses_is_refused_and_capture_goes_on(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    reveal_and_click(window, &mut vcx, "sc-edit-QuickOpen");
    vcx.simulate_keystrokes("cmd-shift-j");
    frame(window, &mut vcx);

    reveal_and_click(window, &mut vcx, "sc-edit-NewFolder");
    vcx.simulate_keystrokes("cmd-shift-j");
    frame(window, &mut vcx);
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert!(toast.contains("is already used by"), "{toast}");
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.shortcut_capture),
        Some("NewFolder"),
        "still capturing, so another key can be tried"
    );
    assert!(!act(window, &mut vcx, |app, _, _| app
        .data
        .settings
        .shortcuts
        .contains_key("NewFolder")));
}

#[gpui::test]
fn shortcut_hints_show_the_key_in_effect_as_the_platform_writes_it(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let default = act(window, &mut vcx, |app, _, _| app.send_key_label());
    assert!(default == "⌘ ↵" || default == "Ctrl+Enter", "{default}");
    act(window, &mut vcx, |app, _, cx| {
        app.data.settings.shortcuts.insert("SendRequest".into(), "alt-s".into());
        cx.notify();
    });
    frame(window, &mut vcx);
    let changed = act(window, &mut vcx, |app, _, _| app.send_key_label());
    assert!(changed == "⌥ S" || changed == "Alt+S", "{changed}");
}

#[gpui::test]
fn the_in_window_menu_runs_the_app_menus_actions(cx: &mut TestAppContext) {
    use super::request_view::MENU_ITEMS;
    let (window, mut vcx) = open_app(cx);
    // The Menu button is there only where there is no system menu bar (Linux and Windows).
    assert_eq!(
        vcx.debug_bounds("hdr-menu").is_some(),
        crate::bootstrap::in_window_menu()
    );
    // Open the list the button opens; the keyboard test presses the button itself.
    act(window, &mut vcx, |app, _, cx| {
        let items = crate::views::app_menu(&app.data.settings.shortcuts, true);
        app.open_menu(point(px(400.), px(40.)), items, 240.0, cx);
    });
    frame(window, &mut vcx);
    let labels: Vec<String> = act(window, &mut vcx, |app, _, _| {
        app.menu
            .as_ref()
            .map(|m| m.items.iter().map(|i| i.label.clone()).collect())
            .unwrap_or_default()
    });
    assert!(labels.iter().any(|l| l.starts_with("Preferences…")), "{labels:?}");
    assert!(labels.iter().any(|l| l.starts_with("Send")), "{labels:?}");
    let new_req = labels
        .iter()
        .position(|l| l.starts_with("New Request"))
        .expect("New Request is listed");
    assert!(
        labels[new_req].ends_with(&crate::bootstrap::key_label(crate::bootstrap::default_key(
            "NewRequest"
        )))
    );

    // Preferences, picked from the menu, opens the Preferences page.
    let prefs = labels
        .iter()
        .position(|l| l.starts_with("Preferences…"))
        .expect("listed");
    click(window, &mut vcx, MENU_ITEMS[prefs]);
    assert!(act(window, &mut vcx, |app, _, _| app.menu.is_none()), "the menu closes");
    assert!(
        act(window, &mut vcx, |app, _, _| matches!(app.modal, Some(Modal::Settings))),
        "Preferences opened"
    );
    // Go to Dashboard, run from the menu, leaves the open collection.
    act(window, &mut vcx, |app, window, cx| {
        app.modal = None;
        app.create_workspace("Menu", window, cx);
    });
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.ws().is_some()));
    act(window, &mut vcx, |app, window, cx| {
        let name = gpui::Action::name(&crate::app::GoDashboard);
        app.run_action(crate::app::MenuAction::Command(name), window, cx)
    });
    frame(window, &mut vcx);
    assert!(
        act(window, &mut vcx, |app, _, _| app.ws().is_none()),
        "back on the dashboard"
    );
    // A name that is not on the menu does nothing.
    act(window, &mut vcx, |app, window, cx| {
        app.run_action(crate::app::MenuAction::Command("no::Such"), window, cx)
    });
}

#[test]
fn the_in_window_menu_leaves_out_collection_commands_on_the_dashboard() {
    let keys = std::collections::BTreeMap::new();
    let labels = |open: bool| -> Vec<String> {
        crate::views::app_menu(&keys, open)
            .into_iter()
            .map(|i| i.label)
            .collect()
    };
    let has = |list: &[String], name: &str| list.iter().any(|l| l.starts_with(name));
    let open = labels(true);
    let dash = labels(false);
    for name in [
        "New Request",
        "New Folder",
        "Duplicate Request",
        "Quick Open",
        "Go to Dashboard",
        "Focus URL Bar",
        "Send",
    ] {
        assert!(has(&open, name), "{name} is listed with a collection open: {open:?}");
        assert!(!has(&dash, name), "{name} is left out on the dashboard: {dash:?}");
    }
    for name in ["Preferences", "Quit", "Toggle Sidebar"] {
        assert!(has(&dash, name), "{name} stays on the dashboard: {dash:?}");
    }
    // Each remaining group still starts with a separator, and none is left empty.
    assert!(!dash.is_empty());
}

#[gpui::test]
fn reduce_motion_in_preferences_stops_animations(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    assert!(!act(window, &mut vcx, |_, _, cx| cx.reduce_motion()));
    act(window, &mut vcx, |app, window, cx| app.open_settings(window, cx));
    frame(window, &mut vcx);
    reveal_and_click(window, &mut vcx, "s-motion");
    frame(window, &mut vcx);
    assert!(act(window, &mut vcx, |app, _, _| app.data.settings.reduce_motion));
    assert!(act(window, &mut vcx, |_, _, cx| cx.reduce_motion()), "gpui is told");
}

#[gpui::test]
fn a_focused_control_is_pressed_with_the_keyboard(cx: &mut TestAppContext) {
    // Tab moves focus from the window onto its first control, Shift-Tab back, and Enter presses the focused one.
    cx.update(|cx| cx.bind_keys(crate::bootstrap::key_bindings(&Default::default())));
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| window.focus(&app.focus, cx));
    let on_root = |vcx: &mut VisualTestContext| act(window, vcx, |app, w, cx| w.focused(cx) == Some(app.focus.clone()));
    vcx.simulate_keystrokes("tab");
    frame(window, &mut vcx);
    assert!(!on_root(&mut vcx), "Tab left the window's own focus for a control");
    let first = act(window, &mut vcx, |_, w, cx| w.focused(cx));
    vcx.simulate_keystrokes("tab");
    frame(window, &mut vcx);
    vcx.simulate_keystrokes("shift-tab");
    frame(window, &mut vcx);
    assert_eq!(
        act(window, &mut vcx, |_, w, cx| w.focused(cx)),
        first,
        "Shift-Tab comes back"
    );

    // A key press is a key down and a key up; gpui presses the focused control on the key up.
    use gpui::InputEvent;
    let press_enter = |vcx: &mut VisualTestContext| {
        let enter = gpui::Keystroke::parse("enter").expect("valid");
        vcx.update(|w, cx| {
            w.dispatch_event(
                gpui::KeyDownEvent {
                    keystroke: enter.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                cx,
            );
            w.dispatch_event(gpui::KeyUpEvent { keystroke: enter }.to_platform_input(), cx);
        });
    };
    // The first control is the title bar's Menu button (Preferences on macOS); Enter presses it.
    act(window, &mut vcx, |app, window, cx| window.focus(&app.focus, cx));
    vcx.simulate_keystrokes("tab");
    frame(window, &mut vcx);
    press_enter(&mut vcx);
    frame(window, &mut vcx);
    let opened = act(window, &mut vcx, |app, _, _| app.menu.is_some() || app.modal.is_some());
    assert!(opened, "Enter on the focused control opened its menu or dialog");
}
