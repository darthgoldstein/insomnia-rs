//! Icons: Insomnia renders FontAwesome Solid (`<Icon icon="…"/>`). We embed the
//! same font file (SIL OFL) and draw glyphs by codepoint.

use crate::ui::*;
use gpui::prelude::*;
use gpui::*;

pub const FA_TTF: &[u8] = include_bytes!("../assets/fa-solid-900.ttf");
pub const FA_FAMILY: &str = "Font Awesome 6 Free";

#[derive(Clone, Copy)]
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
    Trash,
    CaretDown,
    Circle,
    Heart,
    Code,
    ToggleOn,
    ToggleOff,
    Thumbtack,
    Copy,
    Search,
    Check,
    Info,
    Download,
    Clock,
    Bookmark,
    ArrowIn,
    Warning,
    Pen,
    Cloud,
    GripVertical,
    Square,
    SquareCheck,
    Import,
    Lock,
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
            Ic::Trash => '\u{f2ed}',
            Ic::CaretDown => '\u{f0d7}',
            Ic::Circle => '\u{f111}',
            Ic::Heart => '\u{f004}',
            Ic::Code => '\u{f121}',
            Ic::ToggleOn => '\u{f205}',
            Ic::ToggleOff => '\u{f204}',
            Ic::Thumbtack => '\u{f08d}',
            Ic::Copy => '\u{f0c5}',
            Ic::Search => '\u{f002}',
            Ic::Check => '\u{f00c}',
            Ic::Info => '\u{f05a}',
            Ic::Download => '\u{f019}',
            Ic::Clock => '\u{f017}',
            Ic::Bookmark => '\u{f02e}',
            Ic::ArrowIn => '\u{f090}',
            Ic::Warning => '\u{f071}',
            Ic::Pen => '\u{f044}',
            Ic::Cloud => '\u{f0c2}',
            Ic::GripVertical => '\u{f58e}',
            Ic::Square => '\u{f0c8}',
            Ic::SquareCheck => '\u{f14a}',
            Ic::Import => '\u{f56f}',
            Ic::Lock => '\u{f023}',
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

/// Default icon size used by buttons (`text-sm`).
pub fn icon_sm() -> Pixels {
    fs_sm()
}
