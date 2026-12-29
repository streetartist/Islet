//! Live editor. The export path uses the same view and Windows renderer.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "gallery/view.rs"]
mod view;
#[cfg(windows)]
fn main() {
    if let Err(error) = view::start() {
        if std::env::args_os().any(|arg| arg == "--export") {
            eprintln!("{error}");
            std::process::exit(1)
        }
        islet_ui::win::alert("Islet Gallery", &error.to_string());
    }
}
#[cfg(not(windows))]
fn main() {}
