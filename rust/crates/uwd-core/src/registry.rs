use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE,
    REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};

use crate::winutil::{last_error, wide};

fn open_key(root: HKEY, subkey: &str, access: u32) -> Result<HKEY, u32> {
    let sub = wide(subkey);
    let mut key: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, access, &mut key) };
    if status == ERROR_SUCCESS {
        Ok(key)
    } else {
        Err(last_error().max(status))
    }
}

fn create_key(root: HKEY, subkey: &str) -> Result<HKEY, u32> {
    let sub = wide(subkey);
    let mut key: HKEY = std::ptr::null_mut();
    let mut disposition = 0u32;
    let status = unsafe {
        RegCreateKeyExW(
            root,
            sub.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE | KEY_READ,
            std::ptr::null(),
            &mut key,
            &mut disposition,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(key)
    } else {
        Err(status)
    }
}

pub fn close_key(key: HKEY) {
    unsafe {
        RegCloseKey(key);
    }
}

pub fn read_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    let key = open_key(root, subkey, KEY_READ).ok()?;
    let name = wide(value);
    let mut ty = 0u32;
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || ty != REG_SZ || size == 0 {
        close_key(key);
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let mut ty2 = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty2,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    close_key(key);
    if status != ERROR_SUCCESS {
        return None;
    }
    let units = (size as usize) / 2;
    let mut u16s = Vec::with_capacity(units);
    for chunk in buf[..units * 2].chunks_exact(2) {
        u16s.push(u16::from_le_bytes([chunk[0], chunk[1]]));
    }
    let len = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
    Some(String::from_utf16_lossy(&u16s[..len]))
}

pub fn read_dword(root: HKEY, subkey: &str, value: &str) -> Option<u32> {
    let key = open_key(root, subkey, KEY_READ).ok()?;
    let name = wide(value);
    let mut ty = 0u32;
    let mut data = 0u32;
    let mut size = 4u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            std::ptr::null(),
            &mut ty,
            &mut data as *mut u32 as *mut u8,
            &mut size,
        )
    };
    close_key(key);
    if status == ERROR_SUCCESS && ty == REG_DWORD && size >= 4 {
        Some(data)
    } else {
        None
    }
}

pub fn write_string(root: HKEY, subkey: &str, value: &str, data: &str) -> Result<(), u32> {
    let key = create_key(root, subkey)?;
    let name = wide(value);
    let data_w = wide(data);
    let bytes = (data_w.len() * 2) as u32;
    let status = unsafe {
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            data_w.as_ptr() as *const u8,
            bytes,
        )
    };
    close_key(key);
    if status == ERROR_SUCCESS { Ok(()) } else { Err(status) }
}

pub fn write_dword(root: HKEY, subkey: &str, value: &str, data: u32) -> Result<(), u32> {
    let key = create_key(root, subkey)?;
    let name = wide(value);
    let status = unsafe {
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_DWORD,
            &data as *const u32 as *const u8,
            4,
        )
    };
    close_key(key);
    if status == ERROR_SUCCESS { Ok(()) } else { Err(status) }
}

pub fn delete_value(root: HKEY, subkey: &str, value: &str) -> Result<(), u32> {
    let key = match open_key(root, subkey, KEY_WRITE) {
        Ok(k) => k,
        Err(ERROR_FILE_NOT_FOUND) => return Ok(()),
        Err(e) => return Err(e),
    };
    let name = wide(value);
    let status = unsafe { RegDeleteValueW(key, name.as_ptr()) };
    close_key(key);
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(status)
    }
}

pub const HKCU: HKEY = HKEY_CURRENT_USER;
pub const HKLM: HKEY = HKEY_LOCAL_MACHINE;
