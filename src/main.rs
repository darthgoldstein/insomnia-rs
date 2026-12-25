// Platform entry point. Everything the app does at startup lives in `bootstrap`, which the tests drive.
use rustomnia::bootstrap;

fn main() {
    // A worker runs one script or plugin job and exits; it never opens a window.
    if std::env::args().nth(1).as_deref() == Some(rustomnia::sandbox::WORKER_FLAG) {
        let code = rustomnia::sandbox::worker_main(&mut std::io::stdin().lock(), &mut std::io::stdout().lock());
        std::process::exit(code);
    }
    bootstrap::install_crash_log();
    gpui_platform::application().run(bootstrap::start);
}
