use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide_nul(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn from_wide_raw(buf: &[u16]) -> String {
    String::from_utf16_lossy(buf)
}

pub fn local_app_data() -> PathBuf {
    if let Some(v) = std::env::var_os("LOCALAPPDATA") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let mut p = home_dir();
    p.push("AppData");
    p.push("Local");
    p
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Default"))
}

pub fn windows_dir() -> PathBuf {
    std::env::var_os("WINDIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

pub fn data_dir() -> PathBuf {
    local_app_data().join("UWD3")
}

pub fn shell32_path() -> PathBuf {
    windows_dir().join("System32").join("shell32.dll")
}

pub fn explorer_path() -> PathBuf {
    windows_dir().join("explorer.exe")
}

pub fn last_error() -> u32 {
    unsafe { windows_sys::Win32::Foundation::GetLastError() }
}

pub fn os_error(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

pub fn path_from_wide_nul(buf: &[u16]) -> PathBuf {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    PathBuf::from(OsString::from_wide(&buf[..len]))
}

pub fn path_from_utf16(buf: &[u16]) -> PathBuf {
    PathBuf::from(OsString::from_wide(buf))
}
