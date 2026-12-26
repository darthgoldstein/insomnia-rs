//! Palette and theme definitions, plus method and status colours.

use super::*;

#[derive(Debug, Clone, Copy)]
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

pub(crate) fn c(x: u32) -> Hsla {
    rgb(x).into()
}

pub(crate) fn gray(a: f32) -> Hsla {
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

/// The bundled colour themes. The two defaults use this app's accent; the rest were generated from
/// `plugins/themes/*.ts` in the Insomnia source (Apache-2.0, see NOTICE), without the ones that are Insomnia's own.
#[allow(
    clippy::expect_used,
    reason = "themes.json is embedded at compile time and covered by a unit test"
)]
pub fn themes() -> &'static [ThemeDef] {
    static T: std::sync::OnceLock<Vec<ThemeDef>> = std::sync::OnceLock::new();
    T.get_or_init(|| serde_json::from_str(include_str!("../../assets/themes.json")).expect("themes.json"))
}

/// The theme to use for a theme name saved by an earlier build: Insomnia's own themes were dropped, and their
/// names now mean the default theme of the same brightness.
pub fn current_theme(name: &str) -> &str {
    match name {
        "studio-light" | "purple" => "default-light",
        "studio-colorful" | "hyper" | "legacy" => "default",
        other => other,
    }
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
                accent: c(0x8a56fb),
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
            "GET" | "QUERY" => (darken(self.accent), self.font_on_color),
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

#[cfg(test)]
mod tests {
    use super::{Pal, method_label};

    #[test]
    fn both_palettes_colour_every_method_and_status() {
        for pal in [Pal::new(true), Pal::new(false)] {
            for m in [
                "get", "QUERY", "post", "PUT", "patch", "delete", "OPTIONS", "head", "ws", "grpc", "BREW",
            ] {
                let (bg, fg) = pal.method_pill(m);
                assert!(bg.a > 0.0 && fg.a > 0.0, "{m}");
                let _ = pal.method_color(m);
            }
            for code in [0u16, 200, 301, 404, 500] {
                let _ = pal.status_color(code);
            }
        }
        assert_eq!(Pal::new(true).status_color(204), Pal::new(true).success);
        assert_eq!(Pal::new(true).status_color(302), Pal::new(true).accent);
        assert_eq!(Pal::new(true).status_color(418), Pal::new(true).warning);
        assert_eq!(Pal::new(true).status_color(0), Pal::new(true).muted);
        assert_eq!(Pal::new(true).status_color(503), Pal::new(true).danger);
    }

    #[test]
    fn method_labels_are_short_and_readable() {
        assert_eq!(method_label("delete"), "DELE");
        assert_eq!(method_label("grpc"), "gRPC");
        assert_eq!(method_label("options"), "OPTS");
        assert_eq!(method_label("patch"), "PTCH");
        assert_eq!(method_label("PROPFIND"), "PROPF");
        assert_eq!(method_label("get"), "GET");
    }
}
