// Platform entry point. Everything the app does at startup lives in `bootstrap`, which the tests drive.
use insomnia_rs::bootstrap;

fn main() {
    bootstrap::install_crash_log();
    gpui_platform::application().run(bootstrap::start);
}
