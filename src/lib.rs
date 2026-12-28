//! The application as a library, so the binary and the fuzz targets share one implementation.
//! `main.rs` is the platform entry point; everything else lives behind these modules.

// Test fixtures tweak a few fields on a default value; that reads better than struct-update syntax.
#![cfg_attr(test, allow(clippy::field_reassign_with_default))]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::print_stdout,
        clippy::print_stderr
    )
)]

pub mod app;
pub mod bootstrap;
pub mod codegen;
pub mod gitsync;
pub mod grpc;
pub mod http;
pub mod icons;
pub mod io;
pub mod mock;
pub mod model;
pub mod overlays;
pub mod platform;
pub mod plugins;
#[cfg(test)]
mod property;
pub mod sandbox;
pub mod script;
pub mod strings;
#[cfg(test)]
mod test_util;
pub mod tls;
pub mod ui;
pub mod updates;
pub mod upstream;
#[cfg(test)]
mod view_tests;
pub mod views;
pub mod ws;
