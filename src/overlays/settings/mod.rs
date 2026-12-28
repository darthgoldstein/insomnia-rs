//! Settings dialog: theme, network, cookies, layout and plugins.

mod env;

use crate::app::*;
use crate::model::Settings;
use crate::strings::t;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::{h_flex, v_flex};

/// Reads a numeric setting.
type Getter = fn(&Settings) -> u64;
/// Writes a numeric setting.
type Setter = fn(&mut Settings, u64);

/// One labelled row of the settings page: title and description on the left, a control on the right.
pub(in crate::overlays) fn settings_row(p: &Pal, title: &str, desc: &str, control: impl IntoElement) -> Div {
    // The row wraps: at a large interface zoom the control moves under the
    // label instead of running past the dialog's right edge.
    h_flex()
        .px_4()
        .py_3()
        .gap_x_4()
        .gap_y_2()
        .flex_wrap()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(p.border.opacity(0.5))
        .child(
            v_flex()
                .flex_1()
                .min_w(px(160.))
                .gap(px(2.))
                .child(div().text_sm().child(title.to_string()))
                .child(div().text_xs().text_color(p.muted).child(desc.to_string())),
        )
        .child(control)
}

/// Rows for the keyboard shortcuts. Each shows the key in effect and a "Change" button; while a shortcut
/// is being changed, the next key press is saved as its override (see the body's key listener). A saved
/// override takes effect the next time the app starts.
fn shortcut_rows(p: &Pal, s: &Settings, capture: Option<&'static str>, cx: &mut Context<Rustomnia>) -> Vec<AnyElement> {
    crate::bootstrap::SHORTCUTS
        .iter()
        .map(|(name, default, label)| {
            let key = s
                .shortcuts
                .get(*name)
                .map(|k| k.trim())
                .filter(|k| !k.is_empty())
                .unwrap_or(default);
            let note = if key == *default {
                format!("Default · override name {name}")
            } else {
                format!("Changed · default {default} · override name {name}")
            };
            let control = if capture == Some(*name) {
                div()
                    .text_xs()
                    .text_color(p.accent)
                    .debug_selector(move || format!("sc-capture-{name}"))
                    .child("Press the new keys… (Esc cancels)")
                    .into_any_element()
            } else {
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .font_family(MONO)
                            .text_color(p.muted)
                            .child(crate::bootstrap::key_label(key)),
                    )
                    .child(
                        outline_button(format!("sc-edit-{name}"), "Change", p)
                            .debug_selector(move || format!("sc-edit-{name}"))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.shortcut_capture = Some(name);
                                w.focus(&this.focus, cx);
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            };
            settings_row(p, label, &format!("{note} · applies after restart"), control).into_any_element()
        })
        .collect()
}

/// A settings row whose control is an on/off switch for one boolean setting.
fn flag_row(
    p: &Pal,
    window: &mut Window,
    cx: &mut Context<Rustomnia>,
    id: &'static str,
    title: &str,
    desc: &str,
    on: bool,
    field: fn(&mut Settings) -> &mut bool,
) -> Div {
    settings_row(
        p,
        title,
        desc,
        switch(id, on, p, window, cx)
            .aria_label(title.to_string())
            .debug_selector(move || id.to_string())
            .on_click(cx.listener(move |this, _, _w, cx| {
                let f = field(&mut this.data.settings);
                *f = !*f;
                this.data.save();
                cx.notify();
            })),
    )
}

/// The switch for the startup check for a newer release.
fn update_row(p: &Pal, s: &Settings, window: &mut Window, cx: &mut Context<Rustomnia>) -> Div {
    flag_row(
        p,
        window,
        cx,
        "s-updates",
        t("prefs.check_updates"),
        t("prefs.check_updates.desc"),
        s.check_updates,
        |s| &mut s.check_updates,
    )
}

/// A settings row with `−` and `+` buttons around a numeric setting, clamped to `min..=max`.
#[allow(clippy::too_many_arguments, reason = "each argument is a distinct part of one row")]
fn stepper_row(
    p: &Pal,
    cx: &mut Context<Rustomnia>,
    title: &str,
    desc: &str,
    ids: (&'static str, &'static str),
    (get, set): (Getter, Setter),
    (step, min, max): (u64, u64, u64),
    (unit, width): (&str, f32),
    value: u64,
) -> Div {
    let (dec_id, inc_id) = ids;
    settings_row(
        p,
        title,
        desc,
        h_flex()
            .gap_2()
            .items_center()
            .child(
                outline_button(dec_id, "−", p)
                    .debug_selector(move || dec_id.to_string())
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        let v = get(&this.data.settings).saturating_sub(step).max(min);
                        set(&mut this.data.settings, v);
                        this.data.save();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .w(px(width))
                    .text_center()
                    .text_sm()
                    .child(format!("{value}{unit}")),
            )
            .child(
                outline_button(inc_id, "+", p)
                    .debug_selector(move || inc_id.to_string())
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        let v = (get(&this.data.settings) + step).min(max);
                        set(&mut this.data.settings, v);
                        this.data.save();
                        cx.notify();
                    })),
            ),
    )
}

/// The rows for the code editors: text size, tab width, wrapping and line numbers.
fn editor_rows(p: &Pal, s: &Settings, window: &mut Window, cx: &mut Context<Rustomnia>) -> Vec<Div> {
    vec![
        stepper_row(
            p,
            cx,
            t("prefs.editor_font_size"),
            t("prefs.editor_font_size.desc"),
            ("s-ef-", "s-ef+"),
            (
                |s| s.editor_font_size.clamp(8, 32) as u64,
                |s, v| s.editor_font_size = v as u32,
            ),
            (1, 8, 32),
            ("px", 56.),
            s.editor_font_size.clamp(8, 32) as u64,
        ),
        stepper_row(
            p,
            cx,
            t("prefs.editor_tab_width"),
            t("prefs.editor_tab_width.desc"),
            ("s-tab-", "s-tab+"),
            (
                |s| s.editor_tab_size.clamp(1, 8) as u64,
                |s, v| s.editor_tab_size = v as usize,
            ),
            (1, 1, 8),
            ("", 56.),
            s.editor_tab_size.clamp(1, 8) as u64,
        ),
        flag_row(
            p,
            window,
            cx,
            "s-wrap",
            t("prefs.wrap"),
            t("prefs.wrap.desc"),
            s.editor_wrap,
            |s| &mut s.editor_wrap,
        ),
        flag_row(
            p,
            window,
            cx,
            "s-lines",
            t("prefs.line_numbers"),
            t("prefs.line_numbers.desc"),
            s.editor_line_numbers,
            |s| &mut s.editor_line_numbers,
        ),
    ]
}

/// The theme swatches. In auto mode a click assigns the theme to the matching light or dark slot.
fn theme_grid(p: &Pal, s: &Settings, system_dark: bool, cx: &mut Context<Rustomnia>) -> impl IntoElement {
    let mut grid = h_flex()
        .flex_wrap()
        .gap_2()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(p.border.opacity(0.5));
    let current = effective_theme(s, system_dark);
    for (i, t) in themes().iter().enumerate() {
        let sel = t.name == current;
        let name = t.name.clone();
        let swatch = |col: &str| div().w(px(10.)).h(px(18.)).bg(hex(col));
        grid = grid.child(
            h_flex()
                .id(("theme", i))
                .debug_selector(move || format!("theme-{i}"))
                .gap_2()
                .items_center()
                .px_2()
                .h(px(32.))
                .cursor_pointer()
                .rounded(px(3.))
                .border_1()
                .border_color(if sel { p.accent } else { p.border })
                .hover(|d| d.bg(p.hl_xs))
                .child(
                    h_flex()
                        .rounded(px(2.))
                        .overflow_hidden()
                        .child(swatch(&t.bg))
                        .child(swatch(&t.surprise))
                        .child(swatch(&t.success))
                        .child(swatch(&t.danger)),
                )
                .child(div().text_size(fs_sm()).child(t.display.clone()))
                .pressable(t.display.clone(), p)
                .on_click(cx.listener(move |this, _, w, cx| {
                    if this.data.settings.auto_theme {
                        let dark = themes().iter().find(|x| x.name == name).map(|x| x.dark).unwrap_or(true);
                        if dark {
                            this.data.settings.dark_theme = name.clone()
                        } else {
                            this.data.settings.light_theme = name.clone()
                        }
                    } else {
                        this.data.settings.theme = name.clone();
                    }
                    this.refresh_theme(w, cx);
                })),
        );
    }
    v_flex()
        .child(div().px_4().pt_3().text_xs().text_color(p.muted).child("Theme"))
        .child(grid)
}

impl Rustomnia {
    /// One row per plugin file, with a switch that turns it on or off.
    fn plugin_rows(&self, p: &Pal, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        crate::plugins::load_from(&self.plugin_dir)
            .into_iter()
            .enumerate()
            .map(|(i, (name, _))| {
                let on = !self.data.settings.disabled_plugins.contains(&name);
                let file = name.clone();
                let desc = if on {
                    "Enabled"
                } else {
                    "Off: requests and tags do not run it"
                };
                settings_row(
                    p,
                    &name,
                    desc,
                    switch(("pl-sw", i), on, p, window, cx)
                        .aria_label("Plugin enabled")
                        .debug_selector(move || format!("pl-sw-{i}"))
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            let d = &mut this.data.settings.disabled_plugins;
                            match d.iter().position(|x| x == &file) {
                                Some(pos) => {
                                    d.remove(pos);
                                }
                                None => d.push(file.clone()),
                            }
                            this.data.save();
                            cx.notify();
                        })),
                )
                .into_any_element()
            })
            .collect()
    }

    /// While a shortcut is being changed, the next key press becomes its new key. Escape cancels, and a key that
    /// another shortcut already uses is refused so another can be tried.
    fn capture_shortcut_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(name) = self.shortcut_capture else { return };
        cx.stop_propagation();
        if ev.keystroke.key == "escape" {
            self.shortcut_capture = None;
            cx.notify();
            return;
        }
        let Some(text) = crate::bootstrap::keystroke_text(&ev.keystroke) else {
            return;
        };
        if let Some(other) = crate::bootstrap::shortcut_in_use(name, &text, &self.data.settings.shortcuts) {
            // Keep capturing so another key can be tried; Escape still cancels.
            self.toast(
                format!("{text} is already used by {other}. Press another key, or Escape."),
                cx,
            );
            cx.notify();
            return;
        }
        self.shortcut_capture = None;
        self.data.settings.shortcuts.insert(name.to_string(), text.clone());
        self.data.save();
        self.toast(format!("Saved {text} for {name}. Restart to apply it."), cx);
        cx.notify();
    }

    pub(super) fn render_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.pal;
        let s = self.data.settings.clone();
        let system_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );

        let body =
            v_flex()
                .id("settings-body")
                .debug_selector(|| "settings-body".into())
                .h(px(440.))
                .overflow_y_scroll()
                .track_focus(&self.focus)
                .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| this.capture_shortcut_key(ev, cx)))
                .child(settings_row(
                    &p,
                    "Dark theme",
                    "Use the dark colour scheme",
                    switch("s-dark", p.dark, &p, window, cx)
                        .aria_label("Dark theme")
                        .debug_selector(|| "s-dark".into())
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.data.settings.auto_theme = false;
                            let d = !this.data.settings.dark;
                            this.set_dark(d, w, cx);
                        })),
                ))
                .child(settings_row(
                    &p,
                    "Sync with system appearance",
                    "Follow the system's light or dark appearance, using the themes chosen below",
                    switch("s-auto", s.auto_theme, &p, window, cx)
                        .aria_label("Sync with system appearance")
                        .debug_selector(|| "s-auto".into())
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.data.settings.auto_theme = !this.data.settings.auto_theme;
                            this.refresh_theme(w, cx);
                        })),
                ))
                .child(stepper_row(
                    &p,
                    cx,
                    t("prefs.zoom"),
                    t("prefs.zoom.desc"),
                    ("s-z-", "s-z+"),
                    (
                        |s| (s.ui_scale * 100.0).round() as u64,
                        |s, v| s.ui_scale = v as f32 / 100.0,
                    ),
                    (10, 70, 200),
                    ("%", 56.),
                    (s.ui_scale * 100.0).round() as u64,
                ))
                .child(flag_row(
                    &p,
                    window,
                    cx,
                    "s-motion",
                    t("prefs.reduce_motion"),
                    t("prefs.reduce_motion.desc"),
                    s.reduce_motion,
                    |s| &mut s.reduce_motion,
                ))
                .children(editor_rows(&p, &s, window, cx))
                .child(flag_row(
                    &p,
                    window,
                    cx,
                    "s-redir",
                    t("prefs.follow_redirects"),
                    t("prefs.follow_redirects.desc"),
                    s.follow_redirects,
                    |s| &mut s.follow_redirects,
                ))
                .child(flag_row(
                    &p,
                    window,
                    cx,
                    "s-ssl",
                    t("prefs.validate_ssl"),
                    t("prefs.validate_ssl.desc"),
                    s.validate_ssl,
                    |s| &mut s.validate_ssl,
                ))
                .child(flag_row(
                    &p,
                    window,
                    cx,
                    "s-sendc",
                    t("prefs.send_cookies"),
                    t("prefs.send_cookies.desc"),
                    s.send_cookies,
                    |s| &mut s.send_cookies,
                ))
                .child(flag_row(
                    &p,
                    window,
                    cx,
                    "s-storec",
                    t("prefs.store_cookies"),
                    t("prefs.store_cookies.desc"),
                    s.store_cookies,
                    |s| &mut s.store_cookies,
                ))
                .child(flag_row(
                    &p,
                    window,
                    cx,
                    "s-layout",
                    t("prefs.horizontal_layout"),
                    t("prefs.horizontal_layout.desc"),
                    s.horizontal_layout,
                    |s| &mut s.horizontal_layout,
                ))
                .child(stepper_row(
                    &p,
                    cx,
                    t("prefs.timeout"),
                    t("prefs.timeout.desc"),
                    ("s-t-", "s-t+"),
                    (|s| s.timeout_secs, |s, v| s.timeout_secs = v),
                    (5, 1, 600),
                    (" s", 56.),
                    s.timeout_secs,
                ))
                .child(stepper_row(
                    &p,
                    cx,
                    t("prefs.max_redirects"),
                    t("prefs.max_redirects.desc"),
                    ("s-r-", "s-r+"),
                    (|s| s.max_redirects as u64, |s, v| s.max_redirects = v as usize),
                    (1, 0, 50),
                    ("", 40.),
                    s.max_redirects as u64,
                ))
                .child(theme_grid(&p, &s, system_dark, cx))
                .child(settings_row(
                    &p,
                    "HTTP proxy",
                    "e.g. http://localhost:8888 or http://user:pass@host:8888",
                    div().w(px(240.)).child(Input::new(&self.proxy_input)),
                ))
                .child(settings_row(
                    &p,
                    "No proxy",
                    "Comma-separated hosts that bypass the proxy",
                    div().w(px(240.)).child(Input::new(&self.noproxy_input)),
                ))
                .child({
                    let n = crate::plugins::load_from(&self.plugin_dir).len();
                    settings_row(
                        &p,
                        "Plugins",
                        &format!(
                            "{n} installed · JavaScript files in {}",
                            crate::plugins::dir().display()
                        ),
                        h_flex()
                            .gap_2()
                            .child(outline_button("pl-example", "Add example", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::PluginsExample, w, cx)),
                            ))
                            .child(outline_button("pl-open", "Open folder", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::PluginsOpen, w, cx)),
                            )),
                    )
                })
                .child(settings_row(
                    &p,
                    "Reload plugins",
                    "Plugin files are read on every request; this reports what is found",
                    outline_button("pl-reload", "Reload", &p)
                        .debug_selector(|| "pl-reload".into())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            let n = crate::plugins::load_from(&this.plugin_dir).len();
                            this.toast(format!("{n} plugin file(s) loaded; the next request uses them"), cx);
                        })),
                ))
                .children(self.plugin_rows(&p, window, cx))
                .children(shortcut_rows(&p, &s, self.shortcut_capture, cx))
                .child(settings_row(
                    &p,
                    "User agent",
                    "Sent with every request unless a header overrides it",
                    div()
                        .text_xs()
                        .font_family(MONO)
                        .text_color(p.muted)
                        .child(s.user_agent.clone()),
                ))
                .child(update_row(&p, &s, window, cx));
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Preferences", 600.0, body, Some(footer), cx)
    }
}
