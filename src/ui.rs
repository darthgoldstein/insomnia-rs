//! Insomnia design tokens (ported from `ui/css/main.css` and the `default` /
//! `studio-light` plugin themes) plus the small widgets built on them.
//!
//! Insomnia sets `html { font-size: 11px }` and sizes nearly everything in rem
//! (including Tailwind's spacing scale), so one rem = 11px and one Tailwind
//! spacing step = 2.75px.

use gpui::prelude::*;
use gpui::*;

pub const REM: f32 = 11.0;

/// rem -> px
pub fn rem(x: f32) -> Pixels {
    px(x * REM)
}
/// Tailwind spacing step (0.25rem) -> px
pub fn sp(n: f32) -> Pixels {
    px(n * 0.25 * REM)
}

// --padding-* / --line-height-* / --radius-*
pub fn pad_md() -> Pixels {
    rem(1.2)
}
pub fn pad_sm() -> Pixels {
    rem(0.6)
}
pub fn pad_xs() -> Pixels {
    rem(0.4)
}
pub fn lh_sm() -> Pixels {
    rem(2.88)
}
pub fn lh_xs() -> Pixels {
    rem(2.448)
}
pub fn lh_xxs() -> Pixels {
    rem(2.08)
}
pub fn lh_md() -> Pixels {
    rem(3.6)
}
// font sizes (--font-size-*)
pub fn fs_xs() -> Pixels {
    rem(0.7692)
}
pub fn fs_sm() -> Pixels {
    rem(0.923)
}
pub fn fs_lg() -> Pixels {
    rem(1.1538)
}
pub fn fs_xl() -> Pixels {
    rem(1.4615)
}
pub const MONO: &str = "Menlo";

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    /// --color-bg
    pub bg: Hsla,
    /// `.theme--pane` background
    pub panel: Hsla,
    pub sidebar: Hsla,
    pub header: Hsla,
    /// dialog background
    pub dialog: Hsla,
    /// --color-font
    pub text: Hsla,
    /// --hl (full)
    pub muted: Hsla,
    pub hl_xxs: Hsla,
    pub hl_xs: Hsla,
    pub hl_sm: Hsla,
    pub hl_md: Hsla,
    pub hl_lg: Hsla,
    // aliases used throughout the views
    pub border: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    // semantic colours (--color-*) and their foregrounds (--color-font-*)
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub success: Hsla,
    pub notice: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub info: Hsla,
    pub font_on_color: Hsla,
    pub overlay: Hsla,
}

fn c(x: u32) -> Hsla {
    rgb(x).into()
}

fn gray(a: f32) -> Hsla {
    // rgba(130,130,130,a)
    let r: Hsla = Rgba {
        r: 130. / 255.,
        g: 130. / 255.,
        b: 130. / 255.,
        a,
    }
    .into();
    r
}

#[derive(serde::Deserialize, Clone, Debug)]
pub struct ThemeDef {
    pub name: String,
    pub display: String,
    pub dark: bool,
    pub bg: String,
    pub text: String,
    pub panel: String,
    pub sidebar: String,
    pub header: String,
    pub dialog: String,
    pub success: String,
    pub notice: String,
    pub warning: String,
    pub danger: String,
    pub surprise: String,
    pub info: String,
    pub overlay: String,
}

/// All Insomnia themes, generated from `plugins/themes/*.ts` in the Insomnia source.
#[allow(
    clippy::expect_used,
    reason = "themes.json is embedded at compile time and covered by a unit test"
)]
pub fn themes() -> &'static [ThemeDef] {
    static T: std::sync::OnceLock<Vec<ThemeDef>> = std::sync::OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../assets/themes.json")).expect("themes.json"))
}

pub fn hex(s: &str) -> Hsla {
    hexc(s)
}

fn hexc(s: &str) -> Hsla {
    let h = s.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    if h.len() == 8 {
        Rgba {
            r: ((v >> 24) & 255) as f32 / 255.,
            g: ((v >> 16) & 255) as f32 / 255.,
            b: ((v >> 8) & 255) as f32 / 255.,
            a: (v & 255) as f32 / 255.,
        }
        .into()
    } else {
        rgb(v).into()
    }
}

fn luminance(h: Hsla) -> f32 {
    let r = h.to_rgb();
    0.2126 * r.r + 0.7152 * r.g + 0.0722 * r.b
}

impl Pal {
    pub fn from_theme(t: &ThemeDef) -> Pal {
        let hl = (gray(0.05), gray(0.1), gray(0.25), gray(0.35), gray(0.5), gray(1.0));
        let accent = hexc(&t.surprise);
        Pal {
            dark: t.dark,
            bg: hexc(&t.bg),
            panel: hexc(&t.panel),
            sidebar: hexc(&t.sidebar),
            header: hexc(&t.header),
            dialog: hexc(&t.dialog),
            text: hexc(&t.text),
            muted: hl.5,
            hl_xxs: hl.0,
            hl_xs: hl.1,
            hl_sm: hl.2,
            hl_md: hl.3,
            hl_lg: hl.4,
            border: hl.3,
            hover: hl.1,
            active: hl.2,
            accent,
            accent_text: if luminance(accent) > 0.62 {
                c(0x000000)
            } else {
                c(0xffffff)
            },
            success: hexc(&t.success),
            notice: hexc(&t.notice),
            warning: hexc(&t.warning),
            danger: hexc(&t.danger),
            info: hexc(&t.info),
            font_on_color: c(0xffffff),
            overlay: hexc(&t.overlay),
        }
    }

    pub fn by_name(name: &str) -> Pal {
        let all = themes();
        Pal::from_theme(all.iter().find(|t| t.name == name).unwrap_or(&all[0]))
    }

    #[allow(dead_code)]
    pub fn new(dark: bool) -> Pal {
        let hl = (gray(0.05), gray(0.1), gray(0.25), gray(0.35), gray(0.5), gray(1.0));
        if dark {
            // plugins/themes/default.ts
            Pal {
                dark,
                bg: c(0x2C2C2C),
                panel: c(0x292929),
                sidebar: c(0x2C2C2C),
                header: c(0x2C2C2C),
                dialog: c(0x2a2a2a),
                text: c(0xdddddd),
                muted: hl.5,
                hl_xxs: hl.0,
                hl_xs: hl.1,
                hl_sm: hl.2,
                hl_md: hl.3,
                hl_lg: hl.4,
                border: hl.3,
                hover: hl.1,
                active: hl.2,
                accent: c(0xa896ff),
                accent_text: c(0xffffff),
                success: c(0x7ecf2b),
                notice: c(0xf0e137),
                warning: c(0xff9a1f),
                danger: c(0xff5631),
                info: c(0x46c1e6),
                font_on_color: c(0xffffff),
                overlay: Hsla::from(Rgba {
                    r: 30. / 255.,
                    g: 30. / 255.,
                    b: 30. / 255.,
                    a: 0.8,
                }),
            }
        } else {
            // plugins/themes/studio-light.ts over the base theme
            Pal {
                dark,
                bg: c(0xffffff),
                panel: c(0xffffff),
                sidebar: c(0xf7fafc),
                header: c(0xf7fafc),
                dialog: c(0xffffff),
                text: c(0x555555),
                muted: hl.5,
                hl_xxs: hl.0,
                hl_xs: hl.1,
                hl_sm: hl.2,
                hl_md: hl.3,
                hl_lg: hl.4,
                border: hl.3,
                hover: hl.1,
                active: hl.2,
                accent: c(0x6030BF),
                accent_text: c(0xffffff),
                success: c(0x3d9c62),
                notice: c(0xbb9700),
                warning: c(0xd6803e),
                danger: c(0xda5b56),
                info: c(0x003052),
                font_on_color: c(0xffffff),
                overlay: Hsla::from(Rgba {
                    r: 230. / 255.,
                    g: 240. / 255.,
                    b: 250. / 255.,
                    a: 0.8,
                }),
            }
        }
    }

    /// Filled pill colours for a method (`METHOD_PILL_CLASSES`): background + foreground.
    /// Non-GET methods are the theme colour darkened by a 40% black overlay.
    pub fn method_pill(&self, m: &str) -> (Hsla, Hsla) {
        let darken = |h: Hsla| -> Hsla {
            let r = h.to_rgb();
            Hsla::from(Rgba {
                r: r.r * 0.6,
                g: r.g * 0.6,
                b: r.b * 0.6,
                a: 1.0,
            })
        };
        match m.to_uppercase().as_str() {
            "GET" | "QUERY" => (c(0x6B6296), c(0xffffff)),
            "POST" => (darken(self.success), self.font_on_color),
            "PUT" => (darken(self.warning), self.font_on_color),
            "PATCH" => (darken(self.notice), self.font_on_color),
            "DELETE" => (darken(self.danger), self.font_on_color),
            "OPTIONS" | "HEAD" | "WS" => (darken(self.info), self.font_on_color),
            "GRPC" => (darken(self.notice), self.font_on_color),
            _ => (c(0x424242), c(0xffffff)),
        }
    }

    /// Coloured method text (`METHOD_TEXT_CLASSES`).
    pub fn method_color(&self, m: &str) -> Hsla {
        match m.to_uppercase().as_str() {
            "GET" | "QUERY" => self.accent,
            "POST" => self.success,
            "PUT" => self.warning,
            "PATCH" => self.notice,
            "DELETE" => self.danger,
            "OPTIONS" | "HEAD" | "WS" => self.info,
            "GRPC" => self.notice,
            _ => self.text,
        }
    }

    /// StatusTag: 2xx success, 3xx surprise, 4xx warning, 5xx danger.
    pub fn status_color(&self, code: u16) -> Hsla {
        match code {
            200..=299 => self.success,
            300..=399 => self.accent,
            400..=499 => self.warning,
            0 => self.muted,
            _ => self.danger,
        }
    }
}

/// Four-letter label shown on sidebar method pills.
pub fn method_label(m: &str) -> String {
    match m.to_uppercase().as_str() {
        "DELETE" => "DELE".into(),
        "GRPC" => "gRPC".into(),
        "OPTIONS" => "OPTS".into(),
        "PATCH" => "PTCH".into(),
        o if o.len() > 5 => o[..5].to_string(),
        o => o.to_string(),
    }
}

/// Ghost button used throughout Insomnia:
/// `rounded-xs px-2 hover:bg-(--hl-xs) aria-pressed:bg-(--hl-sm)`.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(2.))
        .h(sp(7.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

/// `rounded-xs bg-(--color-surprise) px-4 py-1 text-sm font-semibold text-(--color-font-surprise)`
pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let accent = p.accent;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .bg(p.accent)
        .text_color(p.accent_text)
        .cursor_pointer()
        .hover(move |s| s.bg(accent.opacity(0.9)))
        .child(label.into())
}

/// `rounded-xs border border-(--hl-md) px-4 py-1 text-sm font-semibold hover:bg-(--hl-xs)`
pub fn outline_button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .border_1()
        .border_color(p.hl_md)
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

/// Response header tag (`.tag` / StatusTag / TimeTag / SizeTag).
pub fn tag(label: impl Into<SharedString>, color: Hsla, p: &Pal) -> Div {
    div()
        .flex()
        .items_center()
        .h(lh_xxs())
        .px(pad_sm())
        .mr(pad_xs())
        .rounded(rem(0.2))
        .text_size(fs_sm())
        .font_weight(FontWeight::MEDIUM)
        .bg(color)
        .text_color(if color == p.muted { p.text } else { p.font_on_color })
        .child(label.into())
}

/// Neutral time/size tag.
pub fn plain_tag(label: impl Into<SharedString>, p: &Pal) -> Div {
    div()
        .flex()
        .items_center()
        .h(lh_xxs())
        .px(pad_sm())
        .mr(pad_xs())
        .rounded(rem(0.2))
        .text_size(fs_sm())
        .bg(p.hl_sm)
        .text_color(p.text)
        .child(label.into())
}

/// Request/response pane tab (react-aria `Tab` classes from request-pane.tsx).
pub fn tab_label(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: Option<usize>,
    active: bool,
    p: &Pal,
) -> Stateful<Div> {
    let (hl_sm, text) = (p.hl_sm, p.text);
    let mut d = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(sp(2.))
        .h_full()
        .px(sp(3.))
        .py(sp(1.))
        .cursor_pointer()
        .child(label.into());
    d = if active {
        d.bg(p.hl_xs).text_color(p.text).hover(move |s| s.bg(hl_sm))
    } else {
        d.text_color(p.muted).hover(move |s| s.bg(hl_sm).text_color(text))
    };
    if let Some(n) = count
        && n > 0
    {
        d = d.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(sp(6.))
                .min_w(sp(6.))
                .p(sp(1.))
                .rounded(sp(4.))
                .border_1()
                .border_color(p.muted)
                .text_size(fs_xs())
                .child(n.to_string()),
        );
    }
    d
}

/// Green "has content" dot shown next to a tab label.
pub fn tab_dot(p: &Pal) -> Div {
    let _ = p;
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(sp(6.))
        .min_w(sp(6.))
        .p(sp(1.))
        .rounded(sp(4.))
        .border_1()
        .border_color(gray(1.0))
        .child(div().size(sp(2.)).rounded_full().bg(c(0x22c55e)))
}

pub fn checkbox(id: impl Into<ElementId>, on: bool, p: &Pal) -> Stateful<Div> {
    let mut d = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(rem(1.2))
        .rounded(px(2.))
        .border_1()
        .cursor_pointer()
        .text_size(fs_xs());
    if on {
        d = d
            .bg(p.accent)
            .border_color(p.accent)
            .text_color(p.accent_text)
            .child(crate::icons::icon(crate::icons::Ic::Check, fs_xs()));
    } else {
        d = d.border_color(p.hl_lg);
    }
    d
}

pub fn switch(id: impl Into<ElementId>, on: bool, p: &Pal) -> Stateful<Div> {
    let knob = div().size(px(12.)).rounded_full().bg(gpui::white());
    let mut d = div()
        .id(id)
        .flex()
        .items_center()
        .w(px(30.))
        .h(px(16.))
        .px(px(2.))
        .rounded_full()
        .cursor_pointer();
    if on {
        d = d.bg(p.success).justify_end();
    } else {
        d = d.bg(p.hl_lg).justify_start();
    }
    d.child(knob)
}

pub fn format_size(n: usize) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / 1024.0 / 1024.0)
    }
}

pub fn format_time(ms: u128) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.2} s", ms as f64 / 1000.0)
    }
}

pub fn time_ago(secs_then: u64) -> String {
    let now = crate::model::now_secs();
    let d = now.saturating_sub(secs_then);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} hr ago", d / 3600),
        _ => format!("{} days ago", d / 86400),
    }
}

/// Variants with a leading icon.
pub fn primary_button_i(
    id: impl Into<ElementId>,
    ic: crate::icons::Ic,
    label: impl Into<SharedString>,
    p: &Pal,
) -> Stateful<Div> {
    let accent = p.accent;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .bg(p.accent)
        .text_color(p.accent_text)
        .cursor_pointer()
        .hover(move |s| s.bg(accent.opacity(0.9)))
        .child(crate::icons::icon(ic, fs_sm()))
        .child(label.into())
}

pub fn outline_button_i(
    id: impl Into<ElementId>,
    ic: crate::icons::Ic,
    label: impl Into<SharedString>,
    p: &Pal,
) -> Stateful<Div> {
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .border_1()
        .border_color(p.hl_md)
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(crate::icons::icon(ic, fs_sm()))
        .child(label.into())
}

pub fn header_button_i(
    id: impl Into<ElementId>,
    ic: crate::icons::Ic,
    label: impl Into<SharedString>,
    p: &Pal,
) -> Stateful<Div> {
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .h(sp(7.))
        .px(sp(2.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(crate::icons::icon(ic, fs_sm()))
        .child(label.into())
}

#[cfg(test)]
mod tests {
    // Explicit imports: `use super::*` would pull gpui's `test` attribute into scope and break `#[test]`.
    use super::{Pal, format_size, format_time, method_label, themes, time_ago};
    use crate::model::now_secs;

    #[test]
    fn format_size_switches_units_at_powers_of_1024() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1024 * 1024 - 1), "1024.0 KB");
        assert_eq!(format_size(1024 * 1024), "1.0 MB");
        assert_eq!(format_size(3 * 1024 * 1024 / 2), "1.5 MB");
    }

    #[test]
    fn format_time_switches_to_seconds_at_one_second() {
        assert_eq!(format_time(0), "0 ms");
        assert_eq!(format_time(999), "999 ms");
        assert_eq!(format_time(1000), "1.00 s");
        assert_eq!(format_time(1500), "1.50 s");
    }

    #[test]
    fn time_ago_buckets() {
        let now = now_secs();
        assert_eq!(time_ago(now), "just now");
        assert_eq!(time_ago(now.saturating_sub(120)), "2 min ago");
        assert_eq!(time_ago(now.saturating_sub(7200)), "2 hr ago");
        assert_eq!(time_ago(now.saturating_sub(2 * 86400)), "2 days ago");
        // A timestamp in the future clamps to "just now" instead of underflowing.
        assert_eq!(time_ago(now + 500), "just now");
    }

    #[test]
    fn method_label_shortens_delete_only() {
        assert_eq!(method_label("DELETE"), "DELE");
        assert_eq!(method_label("delete"), "DELE");
    }

    #[test]
    fn every_bundled_theme_builds_a_palette() {
        let all = themes();
        assert!(!all.is_empty());
        let mut names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len(), "theme names must be unique");
        for t in all {
            let p = Pal::from_theme(t);
            assert_eq!(p.method_color("GET"), p.accent, "theme {}", t.name);
        }
    }

    #[test]
    fn method_colours_use_the_palette_and_fall_back_to_text() {
        let p = Pal::from_theme(&themes()[0]);
        assert_eq!(p.method_color("post"), p.success);
        assert_eq!(p.method_color("DELETE"), p.danger);
        assert_eq!(p.method_color("GRPC"), p.notice);
        assert_eq!(p.method_color("SOMETHING"), p.text);
        assert_eq!(p.method_pill("GET").0, crate::ui::hex("#6B6296"));
    }

    #[test]
    fn status_codes_map_to_status_colours() {
        let p = Pal::from_theme(&themes()[0]);
        assert_eq!(p.status_color(200), p.success);
        assert_eq!(p.status_color(302), p.accent);
        assert_eq!(p.status_color(404), p.warning);
        assert_eq!(p.status_color(500), p.danger);
        assert_eq!(p.status_color(0), p.muted);
    }
}
