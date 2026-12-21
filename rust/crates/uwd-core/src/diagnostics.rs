use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::winutil::data_dir;

const MAX_BYTES: u64 = 256 * 1024;
static GATE: Mutex<()> = Mutex::new(());
static START: OnceLock<Instant> = OnceLock::new();

/// Marks process start; call as early as possible in main().
pub fn start_timing() {
    let _ = START.get_or_init(Instant::now);
}

/// Writes an elapsed-time marker (milliseconds since process start).
pub fn timing(label: &str) {
    let elapsed = START.get_or_init(Instant::now).elapsed().as_millis();
    write(&format!("Timing {label}: +{elapsed} ms"));
}

pub fn log_path() -> PathBuf {
    data_dir().join("logs").join("uwd-2.0.log")
}

/// Small append-only diagnostic log under %LOCALAPPDATA%\UWD3\logs.
/// Diagnostics must never interfere with watermark handling.
pub fn write(message: &str) {
    let _ = write_inner(message);
}

fn write_inner(message: &str) -> std::io::Result<()> {
    let _guard = GATE.lock().unwrap_or_else(|e| e.into_inner());
    let path = log_path();
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let _ = fs::rename(&path, path.with_extension("log.old"));
        }
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    let st = unsafe {
        let mut st = std::mem::zeroed();
        GetLocalTime(&mut st);
        st
    };
    writeln!(
        file,
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} [{}] {}",
        st.wYear,
        st.wMonth,
        st.wDay,
        st.wHour,
        st.wMinute,
        st.wSecond,
        st.wMilliseconds,
        std::process::id(),
        message
    )
}
