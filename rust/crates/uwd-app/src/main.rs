#![windows_subsystem = "windows"]

mod assets;
mod gui;

use uwd_core::{diagnostics, startup};

fn main() {
    diagnostics::start_timing();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let background = args.iter().any(|a| a.eq_ignore_ascii_case("--background"));
    let no_startup = args.iter().any(|a| a.eq_ignore_ascii_case("--no-startup"));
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
