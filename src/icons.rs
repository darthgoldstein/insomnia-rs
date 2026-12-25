//! Icons: Insomnia renders FontAwesome Solid (`<Icon icon="…"/>`). We embed the
//! same font file (SIL OFL) and draw glyphs by codepoint.

use gpui::prelude::*;
use gpui::*;

pub const FA_TTF: &[u8] = include_bytes!("../assets/fa-solid-900.ttf");
pub const FA_FAMILY: &str = "Font Awesome 6 Free";

#[derive(Debug, Clone, Copy)]
pub enum Ic {
    Plus,
    ChevronRight,
    ChevronDown,
    ChevronLeft,
    Folder,
    FolderOpen,
    Close,
    CookieBite,
    Ellipsis,
    Gear,
    ArrowIn,
    Trash,
    CaretDown,
    Code,
    ToggleOn,
    ToggleOff,
    Check,
    Info,
    Cloud,
    GripVertical,
    Square,
    SquareCheck,
    Lock,
    Bars,
}

impl Ic {
    pub fn ch(self) -> char {
        match self {
            Ic::Plus => '\u{2b}',
            Ic::ChevronRight => '\u{f054}',
            Ic::ChevronDown => '\u{f078}',
            Ic::ChevronLeft => '\u{f053}',
            Ic::Folder => '\u{f07b}',
            Ic::FolderOpen => '\u{f07c}',
            Ic::Close => '\u{f00d}',
            Ic::CookieBite => '\u{f564}',
            Ic::Ellipsis => '\u{f141}',
            Ic::Gear => '\u{f013}',
            Ic::ArrowIn => '\u{f090}',
            Ic::Trash => '\u{f2ed}',
            Ic::CaretDown => '\u{f0d7}',
            Ic::Code => '\u{f121}',
            Ic::ToggleOn => '\u{f205}',
            Ic::ToggleOff => '\u{f204}',
            Ic::Check => '\u{f00c}',
            Ic::Info => '\u{f05a}',
            Ic::Cloud => '\u{f0c2}',
            Ic::GripVertical => '\u{f58e}',
            Ic::Square => '\u{f0c8}',
            Ic::SquareCheck => '\u{f14a}',
            Ic::Lock => '\u{f023}',
            Ic::Bars => '\u{f0c9}',
        }
    }
}

/// A glyph box. `size` is the font size (Insomnia uses ~`h-3 w-3` = 8.25px or text-size).
pub fn icon(ic: Ic, size: Pixels) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .font_family(FA_FAMILY)
        .font_weight(FontWeight::BLACK)
        .text_size(size)
        .line_height(size)
        .child(ic.ch().to_string())
}

#[cfg(test)]
mod tests {
    use super::{Ic, icon};
    use gpui::px;

    /// Every glyph maps to a non-empty character, and the icon box builds at a given size.
    #[test]
    fn every_glyph_has_a_character_and_builds_a_box() {
        let all = [
            Ic::Plus,
            Ic::ChevronRight,
            Ic::ChevronDown,
            Ic::ChevronLeft,
            Ic::Folder,
            Ic::FolderOpen,
            Ic::Close,
            Ic::CookieBite,
            Ic::Ellipsis,
            Ic::Gear,
            Ic::ArrowIn,
            Ic::Trash,
            Ic::CaretDown,
            Ic::Code,
            Ic::ToggleOn,
            Ic::ToggleOff,
            Ic::Check,
            Ic::Info,
            Ic::Cloud,
            Ic::GripVertical,
            Ic::Square,
            Ic::SquareCheck,
            Ic::Lock,
            Ic::Bars,
        ];
        for ic in all {
            assert!(ic.ch() as u32 > 0);
            let _ = icon(ic, px(12.0));
        }
        assert_eq!(Ic::Plus.ch(), '+');
    }
}
