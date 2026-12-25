//! Renders the app headlessly and compares each scene with its reference image in `tests/snapshots/`.
//!
//! The scenes are the screenshot hook's debug scenes (`--features screenshots`). Rendering needs a GPU or a software
//! Vulkan driver (lavapipe), so the test is ignored by default; the CI `snapshots` job installs lavapipe and the
//! fonts and runs it:
//!
//! ```text
//! cargo test --features screenshots --lib snapshots -- --ignored
//! UPDATE_SNAPSHOTS=1 cargo test --features screenshots --lib snapshots -- --ignored   # rewrite the references
//! ```
//!
//! Text is drawn only with the fonts loaded from `FONT_FILES` (no system font lookup), so the images do not depend on
//! which fonts a machine has. A scene passes when at most `MAX_CHANGED` of its pixels differ by more than
//! `CHANNEL_TOLERANCE` in any channel, which absorbs anti-aliasing differences between GPU drivers.

use crate::app::Rustomnia;
use gpui::{AppContext, HeadlessAppContext, WindowHandle, px, size};
use image::RgbaImage;
use std::path::PathBuf;
use std::sync::Arc;

/// The only fonts the snapshots use, from Ubuntu's fonts-dejavu-core package.
const FONT_FILES: [&str; 2] = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
];

/// Scenes that need no network: the dashboard, an open collection with each request tab, and the main dialogs.
const SCENES: [&str; 9] = [
    "dashboard",
    "params",
    "headers",
    "body",
    "auth",
    "prefs",
    "env",
    "about",
    "light",
];

const CHANNEL_TOLERANCE: u8 = 48;
const MAX_CHANGED: f64 = 0.005;

fn reference(scene: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{scene}.png"))
}

/// Share of pixels that differ by more than the tolerance, or 1.0 when the sizes differ.
fn changed_share(a: &RgbaImage, b: &RgbaImage) -> f64 {
    if a.dimensions() != b.dimensions() {
        return 1.0;
    }
    let changed = a
        .pixels()
        .zip(b.pixels())
        .filter(|(p, q)| {
            p.0.iter()
                .zip(q.0.iter())
                .any(|(x, y)| x.abs_diff(*y) > CHANNEL_TOLERANCE)
        })
        .count();
    changed as f64 / f64::from(a.width() * a.height())
}

fn open() -> (HeadlessAppContext, WindowHandle<Rustomnia>) {
    let text = Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts(
        "DejaVu Sans",
    ));
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
    let fonts: Vec<std::borrow::Cow<'static, [u8]>> = FONT_FILES
        .iter()
        .map(|f| std::borrow::Cow::Owned(std::fs::read(f).unwrap_or_else(|e| panic!("{f}: {e}"))))
        .chain([std::borrow::Cow::Owned(crate::icons::FA_TTF.to_vec())])
        .collect();
    cx.text_system().add_fonts(fonts).expect("fonts");
    cx.update(gpui_component::init);
    let window = cx
        .open_window(size(px(1200.), px(800.)), |window, cx| {
            cx.new(|cx| Rustomnia::new(window, cx))
        })
        .expect("window");
    cx.run_until_parked();
    (cx, window)
}

fn render(cx: &mut HeadlessAppContext, window: WindowHandle<Rustomnia>, scene: &str) -> RgbaImage {
    cx.update(|app| {
        window
            .update(app, |this, window, cx| {
                // Every scene but the dashboard is shown inside the first collection.
                if scene != "dashboard"
                    && this.ws().is_none()
                    && let Some(id) = this.data.workspaces.first().map(|w| w.id.clone())
                {
                    this.open_workspace(&id, window, cx);
                }
                this.debug_scene(scene, window, cx);
            })
            .expect("scene")
    });
    cx.run_until_parked();
    cx.capture_screenshot(window.into()).expect("screenshot")
}

#[test]
#[ignore = "needs a GPU or lavapipe; run by the snapshots CI job"]
fn every_scene_matches_its_reference_image() {
    let update = std::env::var_os("UPDATE_SNAPSHOTS").is_some();
    let mut failures = vec![];
    for scene in SCENES {
        // A fresh app per scene, so one scene's dialog does not show in the next.
        let (mut cx, window) = open();
        let image = render(&mut cx, window, scene);
        let path = reference(scene);
        if update {
            std::fs::create_dir_all(path.parent().expect("dir")).expect("dir");
            image.save(&path).expect("save");
            continue;
        }
        let expected = image::open(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .to_rgba8();
        let share = changed_share(&image, &expected);
        if share > MAX_CHANGED {
            let actual = std::env::temp_dir().join(format!("snapshot-{scene}-actual.png"));
            image.save(&actual).expect("save");
            failures.push(format!(
                "{scene}: {:.2}% of pixels changed; got {}",
                share * 100.0,
                actual.display()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_comparison_counts_only_pixels_past_the_tolerance() {
    let a = RgbaImage::from_pixel(10, 10, image::Rgba([100, 100, 100, 255]));
    let mut b = a.clone();
    b.put_pixel(0, 0, image::Rgba([100 + CHANNEL_TOLERANCE, 100, 100, 255]));
    assert!((changed_share(&a, &b) - 0.0).abs() < f64::EPSILON);
    b.put_pixel(1, 0, image::Rgba([255, 100, 100, 255]));
    assert!((changed_share(&a, &b) - 0.01).abs() < 1e-9);
    assert!((changed_share(&a, &RgbaImage::new(5, 5)) - 1.0).abs() < f64::EPSILON);
}
