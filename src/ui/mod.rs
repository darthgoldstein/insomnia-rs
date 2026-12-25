//! Design tokens, derived from Insomnia's `ui/css/main.css` and its `default` and `studio-light` themes
//! (Apache-2.0, see NOTICE), plus the small widgets built on them.
//!
//! Insomnia sets `html { font-size: 11px }` and sizes nearly everything in rem
//! (including Tailwind's spacing scale), so one rem = 11px and one Tailwind
//! spacing step = 2.75px.

mod controls;
mod format;
mod theme;
mod tokens;

pub use controls::*;
pub use format::*;
pub use theme::*;
pub use tokens::*;

use gpui::prelude::*;
use gpui::*;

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
        assert_eq!(p.method_pill("GET").0, p.method_pill("QUERY").0);
        assert_ne!(
            p.method_pill("GET").0,
            p.accent,
            "the GET pill is a darker shade of the accent"
        );
        assert_eq!(p.method_pill("GET").1, p.font_on_color);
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
