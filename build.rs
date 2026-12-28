//! Windows only: put the app icon into the executable (resource ID 1, which gpui also loads for the window).

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=assets/windows/rustomnia.rc");
    println!("cargo:rerun-if-changed=assets/icon/rustomnia.ico");
    if std::env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        embed_resource::compile("assets/windows/rustomnia.rc", embed_resource::NONE).manifest_required()?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
