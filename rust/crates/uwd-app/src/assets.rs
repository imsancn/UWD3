use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, LoadIconW, HICON,
};

const ICON_BYTES: &[u8] = include_bytes!("../../../../Assets/UWD3.ico");

fn u16_le(data: &[u8], offset: usize) -> Option<u16> {
    let b = data.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_le(data: &[u8], offset: usize) -> Option<u32> {
    let b = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Creates an HICON from an embedded image in the multi-size .ico file.
pub fn load_icon(desired: u32) -> HICON {
    if let Some(icon) = load_from_ico(desired) {
        return icon;
    }
    unsafe { LoadIconW(std::ptr::null_mut(), 32512 as *const u16) }
}

fn load_from_ico(desired: u32) -> Option<HICON> {
    let count = u16_le(ICON_BYTES, 4)? as usize;
    let mut best: Option<(u32, u32, u32)> = None; // (distance, offset, size)
    for i in 0..count {
        let base = 6 + i * 16;
        let width = ICON_BYTES.get(base)?;
        let height = ICON_BYTES.get(base + 1)?;
        let w = if *width == 0 { 256u32 } else { *width as u32 };
        let h = if *height == 0 { 256u32 } else { *height as u32 };
        if w != h {
            continue;
        }
        let size = u32_le(ICON_BYTES, base + 8)?;
        let offset = u32_le(ICON_BYTES, base + 12)?;
        if (offset as usize + size as usize) > ICON_BYTES.len() {
            continue;
        }
        let dist = w.abs_diff(desired);
        if best.map(|(d, _, _)| dist < d).unwrap_or(true) {
            best = Some((dist, offset, size));
        }
    }
    let (_, offset, size) = best?;
    let ptr = unsafe { ICON_BYTES.as_ptr().add(offset as usize) };
    let icon = unsafe {
        CreateIconFromResourceEx(
            ptr,
            size,
            1,
            0x0003_0000,
            desired as i32,
            desired as i32,
            0,
        )
    };
    if icon.is_null() { None } else { Some(icon) }
}
