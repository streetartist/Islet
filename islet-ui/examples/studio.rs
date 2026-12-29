//! Standalone Islet UI motion and typography playground.
//! cargo run -p islet-ui --release --example studio
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "studio/mod.rs"]
mod studio;
#[cfg(windows)]
fn main() {
    if let Err(e) = studio::start() {
        if std::env::args_os().any(|v| v == "--export") {
            eprintln!("{e}");
            std::process::exit(1)
        }
        islet_ui::win::alert("Islet Studio", &e.to_string())
    }
}
#[cfg(not(windows))]
fn main() {}
