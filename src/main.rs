// Test fixtures tweak a few fields on a default value; that reads better than struct-update syntax.
#![cfg_attr(test, allow(clippy::field_reassign_with_default))]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)
)]
mod app;
mod bootstrap;
mod codegen;
mod grpc;
mod http;
mod icons;
mod io;
mod mock;
mod model;
mod overlays;
mod platform;
mod plugins;
mod script;
mod ui;
#[cfg(test)]
mod view_tests;
mod views;
mod ws;

/// Platform entry point. Everything the app does at startup lives in `bootstrap`, which the tests drive.
fn main() {
    bootstrap::install_crash_log();
    gpui_platform::application().run(bootstrap::start);
}
