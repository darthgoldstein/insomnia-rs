// Test fixtures tweak a few fields on a default value; that reads better than struct-update syntax.
#![cfg_attr(test, allow(clippy::field_reassign_with_default))]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)
)]
mod app;
mod codegen;
mod grpc;
mod http;
mod icons;
mod io;
mod mock;
mod model;
mod overlays;
mod plugins;
mod script;
mod ui;
#[cfg(test)]
mod view_tests;
mod views;
mod ws;

use app::*;
use gpui::*;

#[allow(
    clippy::expect_used,
    reason = "a missing bundled icon font is a build error, not a runtime condition"
)]
fn main() {
    install_crash_log();
    gpui_platform::application().run(|cx: &mut gpui::App| {
        gpui_component::init(cx);
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Owned(icons::FA_TTF.to_vec())])
            .expect("load icon font");
        if std::env::var("INSOMNIA_DEBUG_FONTS").is_ok() {
            for n in cx.text_system().all_font_names() {
                if n.to_lowercase().contains("awesome") || n.to_lowercase().contains("fa-") {
                    eprintln!("font: {n}");
                }
            }
        }

        cx.bind_keys([
            KeyBinding::new("cmd-enter", SendRequest, Some("InsomniaApp")),
            KeyBinding::new("cmd-n", NewRequest, Some("InsomniaApp")),
            KeyBinding::new("cmd-shift-n", NewFolder, Some("InsomniaApp")),
            KeyBinding::new("cmd-l", FocusUrl, Some("InsomniaApp")),
            KeyBinding::new("cmd-,", OpenSettings, Some("InsomniaApp")),
            KeyBinding::new("cmd-\\", ToggleSidebar, Some("InsomniaApp")),
            KeyBinding::new("cmd-d", DuplicateRequest, Some("InsomniaApp")),
            KeyBinding::new("escape", CloseOverlay, Some("InsomniaApp")),
            KeyBinding::new("cmd-shift-d", GoDashboard, Some("InsomniaApp")),
            KeyBinding::new("cmd-q", Quit, None),
        ]);

        cx.set_menus(vec![
            Menu {
                name: "insomnia-rs".into(),
                items: vec![
                    MenuItem::action("Preferences…", OpenSettings),
                    MenuItem::separator(),
                    MenuItem::action("Quit insomnia-rs", Quit),
                ],
                disabled: false,
            },
            Menu {
                name: "File".into(),
                items: vec![
                    MenuItem::action("New Request", NewRequest),
                    MenuItem::action("New Folder", NewFolder),
                    MenuItem::action("Duplicate Request", DuplicateRequest),
                    MenuItem::separator(),
                    MenuItem::action("Go to Dashboard", GoDashboard),
                ],
                disabled: false,
            },
            Menu {
                name: "View".into(),
                items: vec![
                    MenuItem::action("Toggle Sidebar", ToggleSidebar),
                    MenuItem::action("Focus URL Bar", FocusUrl),
                ],
                disabled: false,
            },
            Menu {
                name: "Request".into(),
                items: vec![MenuItem::action("Send", SendRequest)],
                disabled: false,
            },
        ]);

        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1360.), px(860.)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("insomnia-rs".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(opts, |window, cx| {
            let view = cx.new(|cx| Insomnia::new(window, cx));
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            #[cfg(feature = "screenshots")]
            if let Ok(dir) = std::env::var("INSOMNIA_SHOT") {
                // Debug: apply each scene in INSOMNIA_SCENES (comma-separated), render offscreen to <dir>/<n>-<scene>.png, then exit.
                let scenes: Vec<String> = std::env::var("INSOMNIA_SCENES")
                    .unwrap_or_default()
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect();
                let v = view.clone();
                window
                    .spawn(cx, async move |cx| {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(800))
                            .await;
                        for (n, scene) in scenes.iter().enumerate() {
                            cx.update(|window, cx| v.update(cx, |this, cx| this.debug_scene(scene, window, cx)))
                                .ok();
                            let wait = if scene == "get"
                                || scene == "post"
                                || scene == "image"
                                || scene == "script-demo"
                                || scene == "runner"
                                || scene == "plugin-demo"
                                || scene == "ws-connect"
                                || scene == "ws-send"
                            {
                                3500
                            } else {
                                700
                            };
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(wait))
                                .await;
                            if scene == "close" || scene == "light" || scene == "dark" || scene.starts_with("theme:") {
                                continue;
                            }
                            let safe: String = scene
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
                                .take(24)
                                .collect();
                            let path = format!("{dir}/{n:02}-{safe}.png");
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
                        eprintln!("SHOTS_DONE");
                        cx.update(|_, cx| cx.quit()).ok();
                    })
                    .detach();
            }
            cx.new(|cx| gpui_component::Root::new(view, window, cx))
        })
        .detach();
        cx.activate(true);
    });
}

/// On panic, write a crash report to the app directory before the default message is printed.
/// The report holds the panic message, location and a backtrace, so a user can attach it to an issue.
fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let now = model::now_secs();
        let path = model::app_dir().join(format!("crash-{now}.log"));
        let report = format!(
            "insomnia-rs {} crashed at unix time {now}\n{info}\n\n{}\n",
            env!("CARGO_PKG_VERSION"),
            std::backtrace::Backtrace::force_capture()
        );
        if std::fs::write(&path, report).is_ok() {
            eprintln!("Crash report written to {}", path.display());
        }
        default(info);
    }));
}
