#![windows_subsystem = "windows"]

mod assets;
mod gui;

use uwd_core::{diagnostics, instance, startup};

fn main() {
    diagnostics::start_timing();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let background = args.iter().any(|a| a.eq_ignore_ascii_case("--background"));
    let no_startup = args.iter().any(|a| a.eq_ignore_ascii_case("--no-startup"));
    // Replace any already-running UWD instance so there is only one active
    // tray icon and monitor after a new version is launched.
    instance::take_over_existing();
    startup::load_language_preference();
    if !no_startup {
        startup::ensure_configured();
    }
    let code = gui::run(background);
    if code != 0 {
        diagnostics::write(&format!("Application exited with code {code}"));
    }
    std::process::exit(code);
}
