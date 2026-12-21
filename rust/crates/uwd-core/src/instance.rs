use std::path::Path;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, BOOL, HANDLE, HWND, LPARAM, TRUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, PostMessageW, WM_APP,
};

use crate::diagnostics;

/// Private window message sent to a running instance to ask it to exit cleanly
/// (remove its tray icon, stop monitoring and destroy its window).
pub const WM_APP_QUIT: u32 = WM_APP + 40;

/// Window class registered by the Rust app (`gui.rs`).
const APP_WINDOW_CLASS: &str = "Uwd3Window";
/// Time allowed for a previous instance to shut down cleanly before it is
/// forcibly terminated.
const GRACEFUL_TIMEOUT: Duration = Duration::from_millis(1500);

struct WindowEntry {
    hwnd: HWND,
    pid: u32,
    class: String,
}

struct Target {
    pid: u32,
    hwnd: HWND,
    image: String,
    process: HANDLE,
}

unsafe extern "system" fn collect_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let entries = &mut *(lparam as *mut Vec<WindowEntry>);
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    let class = if len > 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    };
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != 0 {
        entries.push(WindowEntry { hwnd, pid, class });
    }
    TRUE
}

fn image_name_of(handle: HANDLE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    if ok == 0 || len == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    Path::new(&full)
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
}

/// Executable names used by earlier UWD3 releases (1.x `UWD3.exe`,
/// `UWD3-<version>.exe`, `UWD3-<version>-win-x64.exe`) and the dev binary.
/// Rust 2.x instances are also recognized by their window class, so renamed
/// copies of the portable exe are covered too.
fn is_legacy_image(name: &str) -> bool {
    name == "uwd.exe"
        || name == "uwd3.exe"
        || (name.starts_with("uwd3-") && name.ends_with(".exe"))
}

/// Finds and ends any already-running UWD instance before the new instance
/// starts. The previous window is asked to exit cleanly first (so it removes
/// its tray icon); if it does not exit within `GRACEFUL_TIMEOUT` (for example
/// an older build that does not know the quit message) it is terminated.
///
/// Returns the number of previous instances that were targeted.
pub fn take_over_existing() -> usize {
    unsafe {
        let current_pid = std::process::id();
        let mut entries: Vec<WindowEntry> = Vec::new();
        EnumWindows(
            Some(collect_window_proc),
            &mut entries as *mut Vec<WindowEntry> as LPARAM,
        );

        let mut seen: Vec<u32> = Vec::new();
        let mut targets: Vec<Target> = Vec::new();
        for entry in &entries {
            if entry.pid == current_pid || seen.contains(&entry.pid) {
                continue;
            }
            let is_app_class = entry.class == APP_WINDOW_CLASS;
            let query = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.pid);
            let image = if query.is_null() {
                None
            } else {
                let name = image_name_of(query);
                CloseHandle(query);
                name
            };
            let candidate =
                is_app_class || image.as_deref().map(is_legacy_image).unwrap_or(false);
            if !candidate || seen.contains(&entry.pid) {
                continue;
            }
            seen.push(entry.pid);
            let process = OpenProcess(
                PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                entry.pid,
            );
            targets.push(Target {
                pid: entry.pid,
                hwnd: entry.hwnd,
                image: image.unwrap_or_else(|| "?".to_string()),
                process,
            });
        }
        if targets.is_empty() {
            return 0;
        }

        // Ask every previous instance to exit cleanly first.
        for target in &targets {
            let posted = PostMessageW(target.hwnd, WM_APP_QUIT, 0, 0);
            diagnostics::write(&format!(
                "Found previous instance pid={} image={} (quit message posted={}).",
                target.pid,
                target.image,
                posted != 0
            ));
        }

        let deadline = Instant::now() + GRACEFUL_TIMEOUT;
        let mut count = 0usize;
        for target in &mut targets {
            count += 1;
            if target.process.is_null() {
                diagnostics::write(&format!(
                    "Could not open previous instance pid={} image={} for termination; leaving it running.",
                    target.pid, target.image
                ));
                continue;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            let wait_ms = remaining.as_millis().min(u32::MAX as u128) as u32;
            let wait = WaitForSingleObject(target.process, wait_ms);
            if wait == WAIT_OBJECT_0 {
                diagnostics::write(&format!(
                    "Previous instance pid={} image={} exited cleanly.",
                    target.pid, target.image
                ));
            } else {
                let killed = TerminateProcess(target.process, 0);
                if killed != 0 {
                    WaitForSingleObject(target.process, 1000);
                }
                let reason = if wait == WAIT_TIMEOUT {
                    format!("did not exit within {} ms", GRACEFUL_TIMEOUT.as_millis())
                } else {
                    format!("wait returned {wait}")
                };
                diagnostics::write(&format!(
                    "Previous instance pid={} image={} {}; force terminate ok={}.",
                    target.pid,
                    target.image,
                    reason,
                    killed != 0
                ));
            }
            CloseHandle(target.process);
        }
        count
    }
}
