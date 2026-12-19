use crate::diagnostics;
use crate::i18n as loc;
use crate::registry::{self, HKCU};
use crate::winutil::os_error;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PREFERENCES_KEY: &str = r"Software\XZDDev\UWD3";
const VALUE_NAME: &str = "UWD3";
const START_WITH_WINDOWS: &str = "StartWithWindows";
const LANGUAGE_VALUE: &str = "Language";

pub fn is_enabled() -> bool {
    registry::read_string(HKCU, RUN_KEY, VALUE_NAME)
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

fn read_start_preference() -> Option<u32> {
    registry::read_dword(HKCU, PREFERENCES_KEY, START_WITH_WINDOWS)
}

fn build_command() -> Option<String> {
    let path = std::env::current_exe().ok()?;
    let text = path.to_string_lossy();
    if text.trim().is_empty() {
        None
    } else {
        Some(format!("\"{text}\" --background"))
    }
}

/// Enables sign-in startup on first run unless the user already chose;
/// otherwise keeps the Run command in sync with the current executable path.
pub fn ensure_configured() {
    match read_start_preference() {
        None => {
            let _ = set_enabled(true);
        }
        Some(1) => {
            let Some(expected) = build_command() else {
                return;
            };
            let current = registry::read_string(HKCU, RUN_KEY, VALUE_NAME);
            if current
                .as_deref()
                .map(|c| c.eq_ignore_ascii_case(&expected))
                .unwrap_or(false)
            {
                return;
            }
            match registry::write_string(HKCU, RUN_KEY, VALUE_NAME, &expected) {
                Ok(()) => diagnostics::write(&format!(
                    "Sign-in command updated to {expected} (was {}).",
                    current.as_deref().unwrap_or("missing")
                )),
                Err(code) => diagnostics::write(&format!(
                    "Sign-in command could not be updated: {}",
                    os_error(code)
                )),
            }
        }
        _ => {}
    }
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        let command = build_command().ok_or_else(|| loc::t("StartupExecutableNotFound").to_string())?;
        registry::write_string(HKCU, RUN_KEY, VALUE_NAME, &command)
            .map_err(|code| format!("Run key: {}", os_error(code)))?;
    } else {
        registry::delete_value(HKCU, RUN_KEY, VALUE_NAME)
            .map_err(|code| format!("Run key: {}", os_error(code)))?;
    }
    registry::write_dword(HKCU, PREFERENCES_KEY, START_WITH_WINDOWS, if enabled { 1 } else { 0 })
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
