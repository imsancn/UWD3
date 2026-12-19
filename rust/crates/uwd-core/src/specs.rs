use std::ffi::c_void;

use windows_sys::Win32::Foundation::{FILETIME, LocalFree, SYSTEMTIME};
use windows_sys::Win32::Globalization::{GetDateFormatW, GetTimeFormatW};
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::Time::FileTimeToSystemTime;
use windows_sys::Win32::UI::Shell::IsUserAnAdmin;

use crate::pe;
use crate::registry::{self, HKLM};
use crate::winutil::{from_wide_raw, wide};

const CURRENT_VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
const LOCALE_USER_DEFAULT: u32 = 0x0400;

#[derive(Clone, Debug, Default)]
pub struct WindowsSpecsInfo {
    pub edition: String,
    pub display_version: String,
    pub install_date: String,
    pub evaluation_end_date: String,
    pub os_build: String,
    pub experience_pack_version: String,
}

impl WindowsSpecsInfo {
    pub fn summary(&self) -> Vec<String> {
        let mut parts = Vec::new();
        for p in [&self.edition, &self.os_build, &self.display_version] {
            if !p.trim().is_empty() && p != "—" {
                parts.push(p.trim().to_string());
            }
        }
        parts
    }
}

use std::sync::LazyLock;

type FnBrandingFormatString = unsafe extern "system" fn(*const u16) -> *mut u16;
static BRANDING_FORMAT_STRING: LazyLock<Option<FnBrandingFormatString>> = LazyLock::new(|| unsafe {
    crate::dynlib::load_proc("winbrand.dll", "BrandingFormatString")
        .map(|p| std::mem::transmute::<*const c_void, FnBrandingFormatString>(p))
});

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryLicenseValue(
        name: *const UnicodeString,
        value_type: *mut u32,
        data: *mut c_void,
        length: u32,
        return_length: *mut u32,
    ) -> i32;
}

pub fn read() -> WindowsSpecsInfo {
    let (display_version, install_date) = read_current_version_values();
    WindowsSpecsInfo {
        edition: read_edition(),
        display_version,
        install_date,
        evaluation_end_date: read_evaluation_end_date(),
        os_build: read_os_build(),
        experience_pack_version: String::new(),
    }
}

fn read_edition() -> String {
    let fmt = wide("%WINDOWS_LONG%");
    let Some(branding_fn) = BRANDING_FORMAT_STRING.as_ref() else {
        return "—".to_string();
    };
    let ptr = unsafe { (branding_fn)(fmt.as_ptr()) };
    if !ptr.is_null() {
        let mut len = 0usize;
        unsafe {
            while len < 512 && *ptr.add(len) != 0 {
                len += 1;
            }
        }
        let text = from_wide_raw(unsafe { std::slice::from_raw_parts(ptr, len) });
        unsafe {
            LocalFree(ptr as _);
        }
        if !text.trim().is_empty() {
            return text.trim().to_string();
        }
    }
    if let Some(mut product) = registry::read_string(HKLM, CURRENT_VERSION_KEY, "ProductName") {
        let build = read_build_number();
        if build >= 22000 && product.to_ascii_lowercase().starts_with("windows 10") {
            product = format!("Windows 11{}", &product["Windows 10".len()..]);
        }
        if !product.trim().is_empty() {
            return product;
        }
    }
    "—".to_string()
}

fn read_build_number() -> i32 {
    registry::read_string(HKLM, CURRENT_VERSION_KEY, "CurrentBuildNumber")
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(0)
}

fn read_current_version_values() -> (String, String) {
    let display_version = registry::read_string(HKLM, CURRENT_VERSION_KEY, "DisplayVersion")
        .or_else(|| registry::read_string(HKLM, CURRENT_VERSION_KEY, "ReleaseId"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "—".to_string());
    let install_date = registry::read_dword(HKLM, CURRENT_VERSION_KEY, "InstallDate")
        .filter(|&s| s > 0)
        .and_then(|seconds| unix_to_local_system_time(seconds as i64))
        .map(|st| format_date(&st))
        .unwrap_or_else(|| "—".to_string());
    (display_version, install_date)
}

fn read_os_build() -> String {
    if let Some(build) = registry::read_string(HKLM, CURRENT_VERSION_KEY, "CurrentBuildNumber")
        .or_else(|| registry::read_string(HKLM, CURRENT_VERSION_KEY, "CurrentBuild"))
    {
        if !build.trim().is_empty() {
            return match registry::read_dword(HKLM, CURRENT_VERSION_KEY, "UBR") {
                Some(ubr) => format!("{}.{}", build.trim(), ubr),
                None => build.trim().to_string(),
            };
        }
    }
    "—".to_string()
}

fn read_evaluation_end_date() -> String {
    let value_name = "Kernel-ExpirationDate";
    let mut name_w = wide(value_name);
    let name = UnicodeString {
        length: (value_name.len() * 2) as u16,
        maximum_length: ((value_name.len() + 1) * 2) as u16,
        buffer: name_w.as_mut_ptr(),
    };
    let mut data = [0u8; 64];
    let mut ty = 0u32;
    let mut returned = 0u32;
    let status = unsafe {
        NtQueryLicenseValue(
            &name,
            &mut ty,
            data.as_mut_ptr() as *mut c_void,
            data.len() as u32,
            &mut returned,
        )
    };
    if status != 0 || ty != 3 || returned < 12 {
        return "—".to_string();
    }
    let rd = |offset: usize| u16::from_le_bytes([data[offset], data[offset + 1]]);
    let (year, month, day) = (rd(0), rd(2), rd(4));
    let (hour, minute, second) = (rd(6), rd(8), rd(10));
    if year < 2000 || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return "—".to_string();
    }
    // Convert UTC calendar fields to a FILETIME, then to local time.
    let utc = SYSTEMTIME {
        wYear: year,
        wMonth: month,
        wDayOfWeek: 0,
        wDay: day,
        wHour: hour,
        wMinute: minute,
        wSecond: second,
        wMilliseconds: 0,
    };
    let mut ft = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let ok = unsafe {
        windows_sys::Win32::System::Time::SystemTimeToFileTime(&utc, &mut ft)
    };
    if ok == 0 {
        return "—".to_string();
    }
    let mut local = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    unsafe {
        FileTimeToLocalFileTime(&ft, &mut local);
    }
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    if unsafe { FileTimeToSystemTime(&local, &mut st) } == 0 {
        return "—".to_string();
    }
    format!("{} {}", format_date(&st), format_time(&st))
}

fn unix_to_local_system_time(seconds: i64) -> Option<SYSTEMTIME> {
    let ticks = seconds.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    let ft = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut local = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        if FileTimeToLocalFileTime(&ft, &mut local) == 0 {
            return None;
        }
        if FileTimeToSystemTime(&local, &mut st) == 0 {
            return None;
        }
    }
    Some(st)
}

fn format_date(st: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 80];
    let len = unsafe {
        GetDateFormatW(
            LOCALE_USER_DEFAULT,
            0,
            st,
            std::ptr::null(),
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    if len <= 0 {
        return "—".to_string();
    }
    from_wide_raw(&buf[..(len - 1) as usize])
}

fn format_time(st: &SYSTEMTIME) -> String {
    let mut buf = [0u16; 80];
    let len = unsafe {
        GetTimeFormatW(
            LOCALE_USER_DEFAULT,
            0,
            st,
            std::ptr::null(),
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    if len <= 0 {
        return String::new();
    }
    from_wide_raw(&buf[..(len - 1) as usize])
}

pub fn system_architecture_role() -> String {
    let arch = pe::arch_name();
    let is_admin = unsafe { IsUserAnAdmin() } != 0;
    let role_key = if is_admin {
        "RoleAdministrator"
    } else {
        "RoleStandardUser"
    };
    crate::i18n::tf(
        "SystemArchitectureRole",
        &[arch, crate::i18n::t(role_key)],
    )
}
