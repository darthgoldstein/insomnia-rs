//! Size and spacing tokens: rem scale, padding, line heights, font sizes.

use super::*;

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
/// The monospace font for code and URLs: Menlo on macOS, Consolas on Windows, and the system monospace
/// family elsewhere.
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
#[cfg(target_os = "windows")]
pub const MONO: &str = "Consolas";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const MONO: &str = "monospace";
