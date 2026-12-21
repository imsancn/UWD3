use std::path::{Path, PathBuf};

use crate::diagnostics;
use crate::i18n as loc;
use crate::registry::{self, HKCU};
use crate::task;
use crate::winutil::os_error;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PREFERENCES_KEY: &str = r"Software\XZDDev\UWD3";
const VALUE_NAME: &str = "UWD3";
const START_WITH_WINDOWS: &str = "StartWithWindows";
/// Remembers the executable/command that was last registered in the logon
/// task, so routine launches do not have to talk to Task Scheduler COM.
const STARTUP_TASK_COMMAND: &str = "StartupTaskCommand";
const LANGUAGE_VALUE: &str = "Language";

fn executable_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .filter(|p| !p.as_os_str().is_empty())
}

fn build_command() -> Option<String> {
    let path = executable_path()?;
    let text = path.to_string_lossy();
    if text.trim().is_empty() {
        None
    } else {
        Some(format!("\"{text}\" --background"))
    }
}

fn legacy_run_command() -> Option<String> {
    registry::read_string(HKCU, RUN_KEY, VALUE_NAME).filter(|v| !v.trim().is_empty())
}

fn read_start_preference() -> Option<u32> {
    registry::read_dword(HKCU, PREFERENCES_KEY, START_WITH_WINDOWS)
}

fn install_task(path: &Path, command: &str) -> Result<(), String> {
    let xml = task::build_logon_xml(path)?;
    task::register(&xml)?;
    let _ = registry::write_string(HKCU, PREFERENCES_KEY, STARTUP_TASK_COMMAND, command);
    Ok(())
}

fn remove_task() -> Result<(), String> {
    task::delete()?;
    let _ = registry::delete_value(HKCU, PREFERENCES_KEY, STARTUP_TASK_COMMAND);
    Ok(())
}

/// Sign-in startup is on when the early logon task exists, or a legacy Run
/// value is still present (Task Scheduler unavailable fallback).
pub fn is_enabled() -> bool {
    legacy_run_command().is_some() || task::exists()
}

/// Enables sign-in startup on first run unless the user already chose;
/// otherwise migrates a Run value into the earlier logon task / keeps the
/// registered path in sync with the current executable.
pub fn ensure_configured() {
    match read_start_preference() {
        None => {
            let _ = set_enabled(true);
        }
        Some(1) => {
            let (Some(path), Some(expected)) = (executable_path(), build_command()) else {
                return;
            };
            let marker = registry::read_string(HKCU, PREFERENCES_KEY, STARTUP_TASK_COMMAND);
            let run_entry = legacy_run_command();
            let task_current = marker
                .as_deref()
                .map(|m| m.eq_ignore_ascii_case(&expected))
                .unwrap_or(false);
            if task_current && run_entry.is_none() {
                return;
            }
            match install_task(&path, &expected) {
                Ok(()) => {
                    // Drop the old Run-key entry so the app is not started twice.
                    let _ = registry::delete_value(HKCU, RUN_KEY, VALUE_NAME);
                    diagnostics::write(&format!("Sign-in logon task updated to {expected}."));
                }
                Err(err) => {
                    diagnostics::write(&format!(
                        "Sign-in logon task could not be registered: {err}; keeping Run key fallback."
                    ));
                    let run_matches = run_entry
                        .as_deref()
                        .map(|c| c.eq_ignore_ascii_case(&expected))
                        .unwrap_or(false);
                    if !run_matches {
                        match registry::write_string(HKCU, RUN_KEY, VALUE_NAME, &expected) {
                            Ok(()) => diagnostics::write(&format!(
                                "Sign-in command updated to {expected} (was {}).",
                                run_entry.as_deref().unwrap_or("missing")
                            )),
                            Err(code) => diagnostics::write(&format!(
                                "Sign-in command could not be updated: {}",
                                os_error(code)
                            )),
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        let path = executable_path()
            .ok_or_else(|| loc::t("StartupExecutableNotFound").to_string())?;
        let command =
            build_command().ok_or_else(|| loc::t("StartupExecutableNotFound").to_string())?;
        match install_task(&path, &command) {
            Ok(()) => {
                // Remove the legacy Run value so only the logon task starts the app.
                if let Err(code) = registry::delete_value(HKCU, RUN_KEY, VALUE_NAME) {
                    diagnostics::write(&format!(
                        "Could not remove legacy Run entry: {}",
                        os_error(code)
                    ));
                }
            }
            Err(task_err) => {
                // Task Scheduler may be unavailable in locked-down environments:
                // fall back to the classic Run key instead of failing the toggle.
                diagnostics::write(&format!(
                    "Sign-in logon task registration failed ({task_err}); falling back to Run key."
                ));
                let _ = registry::delete_value(HKCU, PREFERENCES_KEY, STARTUP_TASK_COMMAND);
                registry::write_string(HKCU, RUN_KEY, VALUE_NAME, &command).map_err(|code| {
                    format!("Task Scheduler: {task_err}; Run key: {}", os_error(code))
                })?;
            }
        }
    } else {
        remove_task()?;
        registry::delete_value(HKCU, RUN_KEY, VALUE_NAME)
            .map_err(|code| format!("Run key: {}", os_error(code)))?;
    }
    registry::write_dword(
        HKCU,
        PREFERENCES_KEY,
        START_WITH_WINDOWS,
        if enabled { 1 } else { 0 },
    )
    .map_err(|code| format!("Settings key: {}", os_error(code)))?;
    Ok(())
}

pub fn load_language_preference() {
    let pref = match registry::read_string(HKCU, PREFERENCES_KEY, LANGUAGE_VALUE).as_deref() {
        Some(v) if v.eq_ignore_ascii_case("en-US") => 1,
        Some(v) if v.eq_ignore_ascii_case("zh-CN") => 2,
        _ => 0,
    };
    loc::set_preference(pref);
}

pub fn save_language_preference(pref: u8) {
    loc::set_preference(pref);
    let result = match pref {
        0 => registry::delete_value(HKCU, PREFERENCES_KEY, LANGUAGE_VALUE),
        1 => registry::write_string(HKCU, PREFERENCES_KEY, LANGUAGE_VALUE, "en-US"),
        2 => registry::write_string(HKCU, PREFERENCES_KEY, LANGUAGE_VALUE, "zh-CN"),
        _ => Ok(()),
    };
    if let Err(code) = result {
        diagnostics::write(&format!(
            "Saving language preference failed: {}",
            os_error(code)
        ));
    }
}
