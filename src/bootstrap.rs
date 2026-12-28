//! Startup wiring: key bindings, menus, fonts, the main window and the crash log.
//! The data is built by plain functions and `start` runs against any gpui context, so the
//! headless test context exercises it. Only `main` itself talks to the platform directly.
use crate::app::*;
use crate::strings::t;
use crate::{icons, model};
use gpui::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const WINDOW_SIZE: (f32, f32) = (1360., 860.);
pub const TITLE: &str = "rustomnia";

/// The default written for this platform: the Command key on macOS, Ctrl on Linux and Windows.
const fn native(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") { mac } else { other }
}

/// Every rebindable shortcut: (override name in the data file, default key on this platform, label shown in
/// Preferences).
pub const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("SendRequest", native("cmd-enter", "ctrl-enter"), "Send request"),
    ("NewRequest", native("cmd-n", "ctrl-n"), "New request"),
    ("NewFolder", native("cmd-shift-n", "ctrl-shift-n"), "New folder"),
    ("FocusUrl", native("cmd-l", "ctrl-l"), "Focus the URL bar"),
    ("OpenSettings", native("cmd-,", "ctrl-,"), "Preferences"),
    ("ToggleSidebar", native("cmd-\\", "ctrl-\\"), "Show or hide the sidebar"),
    ("DuplicateRequest", native("cmd-d", "ctrl-d"), "Duplicate request"),
    ("CloseOverlay", "escape", "Close a dialog"),
    ("GoDashboard", native("cmd-shift-d", "ctrl-shift-d"), "Dashboard"),
    ("QuickOpen", native("cmd-p", "ctrl-p"), "Quick open"),
    ("Quit", native("cmd-q", "ctrl-q"), "Quit"),
];

/// The default key of the shortcut called `name` on this platform.
pub fn default_key(name: &str) -> &'static str {
    SHORTCUTS
        .iter()
        .find(|(n, ..)| *n == name)
        .map_or("", |(_, key, _)| *key)
}

/// The key in effect for the shortcut called `name`: the saved override when it parses, otherwise the default.
pub fn key_in_effect(name: &str, overrides: &BTreeMap<String, String>) -> String {
    match overrides.get(name).map(|k| k.trim()) {
        Some(k) if !k.is_empty() && Keystroke::parse_with_os(k, host_os()).is_ok() => k.to_string(),
        _ => default_key(name).to_string(),
    }
}

/// A key as people read it on this platform: `⇧ ⌘ N` on macOS, `Ctrl+Shift+N` on Linux and Windows.
pub fn key_label(key: &str) -> String {
    let Ok(ks) = Keystroke::parse_with_os(key, host_os()) else {
        return key.to_string();
    };
    label_for(&ks, cfg!(target_os = "macos"))
}

fn label_for(ks: &Keystroke, mac: bool) -> String {
    let m = &ks.modifiers;
    let key = match (ks.key.as_str(), mac) {
        ("enter", true) => "↵".to_string(),
        ("enter", false) => "Enter".to_string(),
        ("escape", _) => "Esc".to_string(),
        (k, _) if k.chars().count() == 1 => k.to_uppercase(),
        (k, _) => {
            let mut c = k.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
        }
    };
    if mac {
        let mut parts = vec![];
        for (on, sym) in [(m.control, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.platform, "⌘")] {
            if on {
                parts.push(sym.to_string());
            }
        }
        parts.push(key);
        parts.join(" ")
    } else {
        let mut parts = vec![];
        for (on, name) in [
            (m.control, "Ctrl"),
            (m.platform, "Super"),
            (m.alt, "Alt"),
            (m.shift, "Shift"),
        ] {
            if on {
                parts.push(name.to_string());
            }
        }
        parts.push(key);
        parts.join("+")
    }
}

/// The text a key press is saved as in the data file, or `None` for a press that is only a modifier
/// (or has no key). The text is checked by parsing it back, so the saved shortcut always loads.
pub fn keystroke_text(ks: &Keystroke) -> Option<String> {
    let modifier_only = matches!(
        ks.key.as_str(),
        "" | "shift" | "control" | "alt" | "cmd" | "platform" | "function" | "capslock"
    );
    if modifier_only {
        return None;
    }
    let text = ks.unparse(host_os());
    Keystroke::parse_with_os(&text, host_os()).ok()?;
    Some(text)
}

/// The label of another shortcut that already uses `text`, given the saved overrides. `name` is the shortcut
/// being changed and is not compared with itself. A key is compared as text, so `cmd-s` and `cmd-s` match.
pub fn shortcut_in_use(name: &str, text: &str, overrides: &BTreeMap<String, String>) -> Option<&'static str> {
    SHORTCUTS.iter().find_map(|(other, default, label)| {
        if *other == name {
            return None;
        }
        let key = overrides
            .get(*other)
            .map(|k| k.trim())
            .filter(|k| !k.is_empty())
            .unwrap_or(default);
        (key == text).then_some(*label)
    })
}

/// The keystroke an action uses: the saved override when it parses, otherwise the default. The override is
/// leaked once so that gpui can hold it for the life of the app; a few short strings at startup.
pub fn shortcut(name: &str, default: &'static str, overrides: &BTreeMap<String, String>) -> &'static str {
    let Some(key) = overrides.get(name) else { return default };
    if key.trim().is_empty() || Keystroke::parse_with_os(key.trim(), host_os()).is_err() {
        return default;
    }
    Box::leak(key.trim().to_string().into_boxed_str())
}

fn host_os() -> OperatingSystem {
    if cfg!(target_os = "macos") {
        OperatingSystem::Mac
    } else if cfg!(target_os = "windows") {
        OperatingSystem::Windows
    } else {
        OperatingSystem::Linux
    }
}

/// The app's key bindings, with the saved shortcut overrides applied.
pub fn key_bindings(overrides: &BTreeMap<String, String>) -> Vec<KeyBinding> {
    let app = Some("App");
    let key = |name: &str| shortcut(name, default_key(name), overrides);
    vec![
        KeyBinding::new(key("SendRequest"), SendRequest, app),
        KeyBinding::new(key("NewRequest"), NewRequest, app),
        KeyBinding::new(key("NewFolder"), NewFolder, app),
        KeyBinding::new(key("FocusUrl"), FocusUrl, app),
        KeyBinding::new(key("OpenSettings"), OpenSettings, app),
        KeyBinding::new(key("ToggleSidebar"), ToggleSidebar, app),
        KeyBinding::new(key("DuplicateRequest"), DuplicateRequest, app),
        KeyBinding::new(key("CloseOverlay"), CloseOverlay, app),
        KeyBinding::new(key("GoDashboard"), GoDashboard, app),
        KeyBinding::new(key("QuickOpen"), QuickOpen, app),
        KeyBinding::new(key("Quit"), Quit, None),
        // Move between controls. Text fields that use Tab themselves (the code editors) handle it first.
        KeyBinding::new("tab", FocusNext, app),
        KeyBinding::new("shift-tab", FocusPrev, app),
    ]
}

/// The shortcut overrides in the saved data, read without touching the file otherwise: `start` binds the keys
/// before the window (and its own load) exists. A missing or unreadable file means no overrides.
fn saved_shortcuts() -> BTreeMap<String, String> {
    shortcuts_in(&model::data_path())
}

fn shortcuts_in(path: &Path) -> BTreeMap<String, String> {
    match model::load_from(path) {
        model::LoadResult::Loaded(d) => d.settings.shortcuts,
        _ => BTreeMap::new(),
    }
}

/// Whether the window shows its own menu button: on Linux and Windows, where there is no global menu bar.
pub const fn in_window_menu() -> bool {
    !cfg!(target_os = "macos")
}

/// The action of the app menu item whose action is named `name`, for the in-window menu to run.
pub fn menu_action(name: &str) -> Option<Box<dyn Action>> {
    menus().into_iter().flat_map(|m| m.items).find_map(|item| match item {
        MenuItem::Action { action, .. } if action.name() == name => Some(action),
        _ => None,
    })
}

pub fn menus() -> Vec<Menu> {
    vec![
        Menu {
            name: TITLE.into(),
            items: vec![
                MenuItem::action(t("menu.preferences"), OpenSettings),
                MenuItem::separator(),
                MenuItem::action(t("menu.quit"), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: t("menu.file").into(),
            items: vec![
                MenuItem::action(t("menu.new_request"), NewRequest),
                MenuItem::action(t("menu.new_folder"), NewFolder),
                MenuItem::action(t("menu.duplicate_request"), DuplicateRequest),
                MenuItem::action(t("menu.quick_open"), QuickOpen),
                MenuItem::separator(),
                MenuItem::action(t("menu.go_dashboard"), GoDashboard),
            ],
            disabled: false,
        },
        Menu {
            name: t("menu.view").into(),
            items: vec![
                MenuItem::action(t("menu.toggle_sidebar"), ToggleSidebar),
                MenuItem::action(t("menu.focus_url"), FocusUrl),
            ],
            disabled: false,
        },
        Menu {
            name: t("menu.request").into(),
            items: vec![MenuItem::action(t("menu.send"), SendRequest)],
            disabled: false,
        },
    ]
}

pub fn titlebar() -> TitlebarOptions {
    TitlebarOptions {
        title: Some(TITLE.into()),
        ..Default::default()
    }
}

/// Register fonts, key bindings and menus, then open the main window.
#[allow(
    clippy::expect_used,
    reason = "a missing bundled icon font is a build error, not a runtime condition"
)]
pub fn start(cx: &mut App) {
    gpui_component::init(cx);
    crate::http::clear_spilled_bodies();
    cx.text_system()
        .add_fonts(vec![std::borrow::Cow::Owned(icons::FA_TTF.to_vec())])
        .expect("load icon font");
    log_icon_fonts(
        &cx.text_system().all_font_names(),
        std::env::var_os("RUSTOMNIA_DEBUG_FONTS").is_some(),
    );
    cx.bind_keys(key_bindings(&saved_shortcuts()));
    cx.set_menus(menus());

    let (w, h) = WINDOW_SIZE;
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(w), px(h)), cx))),
        titlebar: Some(titlebar()),
        // Linux desktops match the window to rustomnia.desktop (and its icon) by this id.
        app_id: Some(TITLE.into()),
        ..Default::default()
    };
    cx.open_window(opts, |window, cx| {
        let view = cx.new(|cx| Rustomnia::new(window, cx));
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        #[cfg(feature = "screenshots")]
        screenshots::maybe_run(&view, window, cx);
        // Tests and pictures of the app must not depend on what GitHub answers.
        #[cfg(not(any(test, feature = "screenshots")))]
        view.update(cx, |app, cx| app.check_for_updates(crate::updates::API, cx));
        cx.new(|cx| gpui_component::Root::new(view, window, cx))
    })
    .detach();
    cx.activate(true);
}

/// Diagnostic: list the installed fonts whose names suggest the icon font.
#[allow(
    clippy::print_stderr,
    reason = "font diagnostics are printed only when asked for with an environment variable"
)]
fn log_icon_fonts(names: &[String], enabled: bool) {
    if !enabled {
        return;
    }
    for n in names.iter().filter(|n| is_icon_font_name(n)) {
        eprintln!("font: {n}");
    }
}

pub fn is_icon_font_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("awesome") || lower.contains("fa-")
}

#[cfg(any(feature = "screenshots", test))]
/// Screenshot capture is a debug aid; each scene gets a fixed time to settle before its frame is taken.
pub fn scene_settle_ms(scene: &str) -> u64 {
    const SLOW: [&str; 8] = [
        "get",
        "post",
        "image",
        "script-demo",
        "runner",
        "plugin-demo",
        "ws-connect",
        "ws-send",
    ];
    if SLOW.contains(&scene) { 3500 } else { 700 }
}

#[cfg(any(feature = "screenshots", test))]
/// Scenes that change state without a frame worth keeping.
pub fn captures_frame(scene: &str) -> bool {
    !matches!(scene, "close" | "light" | "dark") && !scene.starts_with("theme:")
}

#[cfg(any(feature = "screenshots", test))]
/// The output file for scene `n`; characters outside `[A-Za-z0-9-]` become `_` and the name is capped at 24.
pub fn capture_path(dir: &str, n: usize, scene: &str) -> String {
    let safe: String = scene
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .take(24)
        .collect();
    format!("{dir}/{n:02}-{safe}.png")
}

#[cfg(any(feature = "screenshots", test))]
pub fn scenes_from_env(list: &str) -> Vec<String> {
    list.split(',').filter(|x| !x.is_empty()).map(String::from).collect()
}

/// Text of a crash report: the version, the time, the panic and the backtrace.
pub fn crash_report(version: &str, now: u64, panic: &str, backtrace: &str) -> String {
    format!("rustomnia {version} crashed at unix time {now}\n{panic}\n\n{backtrace}\n")
}

/// Write a crash report into `dir`, returning the file written.
pub fn write_crash_report(dir: &Path, now: u64, report: &str) -> Option<PathBuf> {
    let path = dir.join(format!("crash-{now}.log"));
    std::fs::write(&path, report).ok().map(|()| path)
}

/// On panic, write a crash report to the app directory before the default message is printed.
/// The report holds the panic message, location and a backtrace, so a user can attach it to an issue.
#[allow(
    clippy::print_stderr,
    reason = "the crash report path is printed as the app goes down, when no window can show it"
)]
pub fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let now = model::now_secs();
        let report = crash_report(
            env!("CARGO_PKG_VERSION"),
            now,
            &info.to_string(),
            &std::backtrace::Backtrace::force_capture().to_string(),
        );
        if let Some(path) = write_crash_report(&model::app_dir(), now, &report) {
            eprintln!("Crash report written to {}", path.display());
        }
        default(info);
    }));
}

/// Debug aid for capturing screenshots of named scenes; enabled by the `screenshots` feature.
#[cfg(feature = "screenshots")]
mod screenshots {
    use super::*;

    #[allow(
        clippy::print_stderr,
        reason = "scripts/screenshots-xvfb.sh reads these markers from stderr"
    )]
    pub fn maybe_run(view: &Entity<Rustomnia>, window: &mut Window, cx: &mut App) {
        if let Ok(dir) = std::env::var("RUSTOMNIA_SHOT") {
            let scenes = scenes_from_env(&std::env::var("RUSTOMNIA_SCENES").unwrap_or_default());
            let v = view.clone();
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(800))
                        .await;
                    for (n, scene) in scenes.iter().enumerate() {
                        cx.update(|window, cx| v.update(cx, |this, cx| this.debug_scene(scene, window, cx)))
                            .ok();
                        let wait = scene_settle_ms(scene);
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(wait))
                            .await;
                        if !captures_frame(scene) {
                            continue;
                        }
                        let path = capture_path(&dir, n, scene);
                        // Ask for a fresh frame so the capture shows this scene, not the previous one.
                        cx.update(|window, _| window.refresh()).ok();
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(400))
                            .await;
                        cx.update(|window, _| match window.render_to_image() {
                            Ok(img) => {
                                img.save(&path).ok();
                            }
                            // Platforms without offscreen rendering (Linux today) hand the capture to
                            // scripts/screenshots-xvfb.sh, which screenshots the window at this moment.
                            Err(_) => eprintln!("SHOT_EXTERNAL {path}"),
                        })
                        .ok();
                    }
                    // Leave the window up a moment: on Linux the script grabs the last scene from the screen
                    // only after reading its marker, and a window that has already closed grabs as black.
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(1500))
                        .await;
                    eprintln!("SHOTS_DONE");
                    cx.update(|_, cx| cx.quit()).ok();
                })
                .detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SHORTCUTS, TITLE, capture_path, captures_frame, crash_report, install_crash_log, is_icon_font_name,
        key_bindings, log_icon_fonts, menus, scene_settle_ms, scenes_from_env, shortcut, start, titlebar,
        write_crash_report,
    };
    use super::{host_os, keystroke_text, shortcut_in_use};
    use gpui::{Keystroke, TestAppContext};
    use std::collections::BTreeMap;

    #[test]
    fn a_pressed_key_is_saved_as_text_that_parses_back_and_a_modifier_alone_is_not() {
        let ks = Keystroke::parse_with_os("cmd-shift-q", host_os()).expect("valid");
        let text = keystroke_text(&ks).expect("saved");
        assert_eq!(Keystroke::parse_with_os(&text, host_os()).expect("parses"), ks);
        let modifier = Keystroke {
            modifiers: Default::default(),
            key: "shift".into(),
            key_char: None,
        };
        assert!(keystroke_text(&modifier).is_none());
    }

    #[test]
    fn a_key_already_used_by_another_shortcut_is_reported_by_its_label() {
        let mut o = BTreeMap::new();
        let dup = super::default_key("DuplicateRequest");
        assert_eq!(shortcut_in_use("NewRequest", dup, &o), Some("Duplicate request"));
        assert_eq!(
            shortcut_in_use("DuplicateRequest", dup, &o),
            None,
            "a shortcut does not clash with itself"
        );
        assert_eq!(shortcut_in_use("NewRequest", "cmd-j", &o), None);
        o.insert("QuickOpen".into(), "cmd-j".into());
        assert_eq!(shortcut_in_use("NewRequest", "cmd-j", &o), Some("Quick open"));
    }

    #[test]
    fn the_shortcut_table_lists_every_binding_with_its_default() {
        let none = BTreeMap::new();
        // Every rebindable shortcut, plus Tab and Shift-Tab to move between controls.
        assert_eq!(key_bindings(&none).len(), SHORTCUTS.len() + 2);
        for (name, default, _) in SHORTCUTS {
            assert_eq!(shortcut(name, default, &none), *default, "{name}");
        }
    }

    #[test]
    fn thirteen_key_bindings_are_registered() {
        use std::collections::BTreeMap;
        assert_eq!(key_bindings(&BTreeMap::new()).len(), 13);
    }

    #[test]
    fn shortcuts_are_read_from_the_data_file_given() {
        let dir = std::env::temp_dir().join("rustomnia-shortcut-read-test");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("data.json");
        std::fs::write(
            &path,
            r#"{"workspaces":[],"settings":{"shortcuts":{"SendRequest":"cmd-shift-s"}}}"#,
        )
        .expect("write");
        let found = super::shortcuts_in(&path);
        assert_eq!(found.get("SendRequest").map(String::as_str), Some("cmd-shift-s"));
        assert!(super::shortcuts_in(&dir.join("missing.json")).is_empty());
    }

    #[test]
    fn a_valid_shortcut_override_replaces_the_default_and_a_bad_one_is_ignored() {
        use std::collections::BTreeMap;
        let mut o = BTreeMap::new();
        o.insert("SendRequest".to_string(), "cmd-shift-s".to_string());
        o.insert("NewRequest".to_string(), "cmd-x-y".to_string());
        o.insert("NewFolder".to_string(), "   ".to_string());
        assert_eq!(shortcut("SendRequest", "cmd-enter", &o), "cmd-shift-s");
        assert_eq!(shortcut("NewRequest", "cmd-n", &o), "cmd-n");
        assert_eq!(shortcut("NewFolder", "cmd-shift-n", &o), "cmd-shift-n");
        assert_eq!(shortcut("FocusUrl", "cmd-l", &o), "cmd-l");
        assert_eq!(key_bindings(&o).len(), 13);
    }

    #[test]
    fn defaults_use_the_command_key_on_macos_and_ctrl_elsewhere() {
        let send = super::default_key("SendRequest");
        if cfg!(target_os = "macos") {
            assert_eq!(send, "cmd-enter");
        } else {
            assert_eq!(send, "ctrl-enter");
        }
        assert_eq!(super::default_key("CloseOverlay"), "escape");
        let picked = super::native("cmd-x", "ctrl-x");
        assert_eq!(picked == "cmd-x", cfg!(target_os = "macos"));
        assert_eq!(super::default_key("NoSuchShortcut"), "");
        for (name, default, _) in SHORTCUTS {
            assert!(Keystroke::parse(default).is_ok(), "{name}: {default}");
            if *name != "CloseOverlay" {
                assert_eq!(default.starts_with("cmd-"), cfg!(target_os = "macos"), "{name}");
            }
        }
    }

    #[test]
    fn the_key_in_effect_is_the_override_when_it_parses() {
        let mut o = BTreeMap::new();
        assert_eq!(super::key_in_effect("NewRequest", &o), super::default_key("NewRequest"));
        o.insert("NewRequest".to_string(), "alt-n".to_string());
        assert_eq!(super::key_in_effect("NewRequest", &o), "alt-n");
        o.insert("NewRequest".to_string(), "  ".to_string());
        assert_eq!(super::key_in_effect("NewRequest", &o), super::default_key("NewRequest"));
        o.insert("NewRequest".to_string(), "cmd-x-y".to_string());
        assert_eq!(super::key_in_effect("NewRequest", &o), super::default_key("NewRequest"));
    }

    #[test]
    fn keys_are_labelled_as_each_platform_writes_them() {
        let ks = |s: &'static str| Keystroke::parse(s).expect("valid");
        assert_eq!(super::label_for(&ks("cmd-shift-n"), true), "⇧ ⌘ N");
        assert_eq!(super::label_for(&ks("cmd-enter"), true), "⌘ ↵");
        assert_eq!(super::label_for(&ks("ctrl-alt-escape"), true), "⌃ ⌥ Esc");
        assert_eq!(super::label_for(&ks("ctrl-shift-n"), false), "Ctrl+Shift+N");
        assert_eq!(super::label_for(&ks("ctrl-enter"), false), "Ctrl+Enter");
        assert_eq!(super::label_for(&ks("cmd-alt-pageup"), false), "Super+Alt+Pageup");
        let here = super::key_label(super::default_key("NewFolder"));
        assert!(here == "⇧ ⌘ N" || here == "Ctrl+Shift+N", "{here}");
        assert_eq!(
            super::key_label("not-a-key-"),
            "not-a-key-",
            "text that does not parse is shown as it is"
        );
    }

    #[test]
    fn menu_items_can_be_found_by_their_action_name() {
        let quit = super::menu_action(gpui::Action::name(&crate::app::Quit)).expect("Quit is on the menu");
        assert_eq!(quit.name(), gpui::Action::name(&crate::app::Quit));
        assert!(super::menu_action("no::Such").is_none());
        assert_eq!(super::in_window_menu(), !cfg!(target_os = "macos"));
    }

    #[test]
    fn the_menu_bar_has_the_four_menus_in_order() {
        let names: Vec<String> = menus().iter().map(|m| m.name.to_string()).collect();
        assert_eq!(names, [TITLE, "File", "View", "Request"]);
    }

    #[test]
    fn titlebar_carries_the_app_title() {
        assert_eq!(titlebar().title.as_deref(), Some(TITLE));
    }

    #[test]
    fn icon_font_names_are_recognised_case_insensitively() {
        assert!(is_icon_font_name("Font Awesome 6 Free"));
        assert!(is_icon_font_name("FA-solid"));
        assert!(!is_icon_font_name("Inter"));
    }

    #[test]
    fn scenes_settle_longer_when_they_send_requests() {
        assert_eq!(scene_settle_ms("get"), 3500);
        assert_eq!(scene_settle_ms("ws-send"), 3500);
        assert_eq!(scene_settle_ms("sidebar"), 700);
    }

    #[test]
    fn state_only_scenes_are_not_captured() {
        assert!(!captures_frame("close"));
        assert!(!captures_frame("dark"));
        assert!(!captures_frame("theme:solarized"));
        assert!(captures_frame("get"));
    }

    #[test]
    fn capture_names_are_numbered_and_sanitised() {
        assert_eq!(capture_path("/out", 3, "get"), "/out/03-get.png");
        assert_eq!(capture_path("/out", 12, "a b/c.d"), "/out/12-a_b_c_d.png");
        let long = "x".repeat(40);
        assert_eq!(capture_path("/o", 0, &long), format!("/o/00-{}.png", "x".repeat(24)));
    }

    #[test]
    fn scene_lists_skip_empty_entries() {
        assert_eq!(scenes_from_env("a,,b,"), ["a", "b"]);
        assert!(scenes_from_env("").is_empty());
    }

    #[test]
    fn crash_reports_name_the_version_time_and_both_texts() {
        let text = crash_report("9.9.9", 42, "boom", "frames");
        assert!(text.starts_with("rustomnia 9.9.9 crashed at unix time 42\n"));
        assert!(text.contains("boom"));
        assert!(text.ends_with("frames\n"));
    }

    #[test]
    fn crash_reports_are_written_into_the_directory() {
        let dir = std::env::temp_dir().join(format!("rustomnia-crash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = write_crash_report(&dir, 7, "report").unwrap();
        assert_eq!(path.file_name().unwrap(), "crash-7.log");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "report");
        assert!(write_crash_report(&dir.join("missing"), 7, "x").is_none());
    }

    #[gpui::test]
    fn startup_opens_the_main_window(cx: &mut TestAppContext) {
        cx.update(start);
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| cx.windows().len()), 1);
        log_icon_fonts(&["Font Awesome 6 Free".to_string(), "Inter".to_string()], true);
    }

    #[test]
    fn a_panic_leaves_a_crash_report_in_the_app_directory() {
        let dir = crate::model::app_dir();
        std::fs::create_dir_all(&dir).unwrap();
        install_crash_log();
        let marker = format!("probe-{}", std::process::id());
        let _ = std::panic::catch_unwind(|| panic!("{marker}"));
        let found = std::fs::read_dir(&dir).unwrap().flatten().any(|e| {
            e.file_name().to_string_lossy().starts_with("crash-")
                && std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains(&marker))
        });
        assert!(found, "no crash report mentions {marker}");
    }
}
