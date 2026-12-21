use std::ffi::c_void;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::Graphics::Gdi::{
    RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, ReadProcessMemory, WriteProcessMemory,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE,
    TH32CS_SNAPMODULE32,
};
use windows_sys::Win32::System::Memory::{VirtualProtectEx, PAGE_EXECUTE_READWRITE};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetParent, GetShellWindow, GetWindowThreadProcessId,
    IsWindowVisible, SendMessageW, WM_COMMAND,
};

use crate::diagnostics;
use crate::i18n as loc;
use crate::pe;
use crate::resolver;
use crate::status::StatusReport;
use crate::winutil::{
    data_dir, explorer_path, from_wide_nul, last_error, os_error, shell32_path, wide,
};

const DOTNET_TICKS_EPOCH: u64 = 504_911_232_000_000_000;
const SHOW_DESKTOP_ICONS_COMMAND: usize = 0x7402;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SavedResolution {
    image_path: String,
    length: i64,
    last_write_utc_ticks: i64,
    timestamp: u32,
    image_size: u32,
    rva: u64,
    function_size: u32,
    resolution: String,
}

#[derive(Clone, Debug)]
struct CachedResolution {
    image_path: String,
    length: u64,
    last_write_ticks: u64,
    rva: u32,
    resolution: String,
}

static CACHED: LazyLock<Mutex<Option<CachedResolution>>> = LazyLock::new(|| Mutex::new(None));

fn saved_resolution_path() -> PathBuf {
    data_dir().join("Symbols").join("resolution.json")
}

fn file_stamp(path: &std::path::Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let write_ticks = meta.last_write_time().checked_add(DOTNET_TICKS_EPOCH)?;
    Some((meta.len(), write_ticks))
}

fn load_saved_resolution() -> Option<SavedResolution> {
    let text = fs::read_to_string(saved_resolution_path()).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_resolution(resolution: &SavedResolution) {
    let path = saved_resolution_path();
    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }
    let temp = path.with_extension("json.tmp");
    let Ok(json) = serde_json::to_string(resolution) else {
        return;
    };
    if fs::write(&temp, json).is_ok() {
        let _ = fs::remove_file(&path);
        if let Err(err) = fs::rename(&temp, &path) {
            diagnostics::write(&format!("Saving resolution cache failed: {err}"));
        }
    }
}

fn resolve_watermark_rva() -> Result<(u32, String), String> {
    let mut cache = CACHED.lock().unwrap_or_else(|e| e.into_inner());
    let image_path = shell32_path();
    let image_text = image_path.to_string_lossy().to_string();
    let Some((file_len, write_ticks)) = file_stamp(&image_path) else {
        return Err(loc::tf(
            "PatcherNoChangeMade",
            &[&format!("shell32.dll: {}", os_error(last_error()))],
        ));
    };
    if let Some(cached) = cache.as_ref() {
        if cached.image_path.eq_ignore_ascii_case(&image_text)
            && cached.length == file_len
            && cached.last_write_ticks == write_ticks
        {
            return Ok((cached.rva, cached.resolution.clone()));
        }
    }

    let machine = pe::machine_for_current_arch();

    // Fast path: validate the saved resolution by reading only the PE header and
    // the exception directory (~300 KB instead of the whole ~8 MB shell32.dll).
    if let Some(saved) = load_saved_resolution() {
        if saved.image_path.eq_ignore_ascii_case(&image_text)
            && saved.length == file_len as i64
            && saved.last_write_utc_ticks == write_ticks as i64
            && pe::validate_saved_resolution_file(
                &image_path,
                machine,
                saved.timestamp,
                saved.image_size,
                saved.rva,
                saved.function_size,
            )
        {
            diagnostics::write(&format!(
                "Using saved watermark resolution 0x{:X} ({}).",
                saved.rva, saved.resolution
            ));
            let rva = saved.rva as u32;
            *cache = Some(CachedResolution {
                image_path: image_text,
                length: file_len,
                last_write_ticks: write_ticks,
                rva,
                resolution: saved.resolution.clone(),
            });
            return Ok((rva, saved.resolution));
        }
    }

    // Resolution cache missed or no longer valid: read the full image for PDB matching.
    let bytes = fs::read(&image_path).map_err(|e| e.to_string())?;
    let identity = pe::try_read_identity(&bytes, machine);
    let outcome = resolver::try_resolve(&image_path, &bytes, machine);
    if let Some(match_info) = outcome.resolved {
        diagnostics::write(&format!(
            "Resolved watermark RVA 0x{:X} ({}).",
            match_info.rva, match_info.resolution
        ));
        let (timestamp, image_size) = identity.unwrap_or((0, 0));
        save_resolution(&SavedResolution {
            image_path: image_text.clone(),
            length: file_len as i64,
            last_write_utc_ticks: write_ticks as i64,
            timestamp,
            image_size,
            rva: match_info.rva as u64,
            function_size: match_info.function_size,
            resolution: match_info.resolution.clone(),
        });
        *cache = Some(CachedResolution {
            image_path: image_text,
            length: file_len,
            last_write_ticks: write_ticks,
            rva: match_info.rva,
            resolution: match_info.resolution.clone(),
        });
        return Ok((match_info.rva, match_info.resolution));
    }
    diagnostics::write(&format!(
        "Watermark resolution failed: {}",
        outcome.diagnostic
    ));
    Err(loc::tf("PatcherNoChangeMade", &[&outcome.diagnostic]))
}

fn patch_bytes() -> &'static [u8] {
    #[cfg(target_arch = "aarch64")]
    {
        &[0xC0, 0x03, 0x5F, 0xD6] // ARM64 RET
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        &[0xC3] // x64 RET
    }
}

pub enum ModuleLookup {
    Found(u64),
    ProcessMissing,
    Shell32Missing,
}

pub fn find_shell32_base(pid: u32) -> ModuleLookup {
    let snapshot = unsafe {
        CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid)
    };
    if snapshot == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE || snapshot.is_null() {
        return ModuleLookup::ProcessMissing;
    }
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    let mut ok = unsafe { Module32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let name = from_wide_nul(&entry.szModule);
        if name.eq_ignore_ascii_case("shell32.dll") {
            let base = entry.modBaseAddr as usize as u64;
            unsafe {
                CloseHandle(snapshot);
            }
            return ModuleLookup::Found(base);
        }
        ok = unsafe { Module32NextW(snapshot, &mut entry) };
    }
    unsafe {
        CloseHandle(snapshot);
    }
    ModuleLookup::Shell32Missing
}

pub fn find_explorer_pid() -> Option<u32> {
    let shell_window = unsafe { GetShellWindow() };
    if shell_window.is_null() {
        return None;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(shell_window, &mut pid);
    }
    if pid == 0 {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    unsafe {
        CloseHandle(handle);
    }
    if ok == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    let expected = explorer_path().to_string_lossy().to_string();
    if path.eq_ignore_ascii_case(&expected) {
        Some(pid)
    } else {
        None
    }
}

fn open_explorer(pid: u32) -> Result<HANDLE, String> {
    let access = PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE;
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        Err(loc::t("PatcherOpenExplorerFailed").to_string())
    } else {
        Ok(handle)
    }
}

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn read_memory(handle: HANDLE, address: u64, buffer: &mut [u8]) -> Result<(), String> {
    let mut read = 0usize;
    let ok = unsafe {
        ReadProcessMemory(
            handle,
            address as *const c_void,
            buffer.as_mut_ptr() as *mut c_void,
            buffer.len(),
            &mut read,
        )
    };
    if ok == 0 || read != buffer.len() {
        Err(loc::t("PatcherReadRoutineFailed").to_string())
    } else {
        Ok(())
    }
}

fn write_memory_protected(handle: HANDLE, address: u64, data: &[u8]) -> Result<(), String> {
    let mut old_protect = 0u32;
    let ok = unsafe {
        VirtualProtectEx(
            handle,
            address as *const c_void,
            data.len(),
            PAGE_EXECUTE_READWRITE,
            &mut old_protect,
        )
    };
    if ok == 0 {
        return Err(loc::t("PatcherProtectFailed").to_string());
    }
    let mut written = 0usize;
    let ok = unsafe {
        WriteProcessMemory(
            handle,
            address as *const c_void,
            data.as_ptr() as *const c_void,
            data.len(),
            &mut written,
        )
    };
    let result = if ok == 0 || written != data.len() {
        Err(loc::t("PatcherWriteFailed").to_string())
    } else {
        unsafe {
            FlushInstructionCache(handle, address as *const c_void, data.len());
        }
        Ok(())
    };
    let mut ignored = 0u32;
    unsafe {
        VirtualProtectEx(
            handle,
            address as *const c_void,
            data.len(),
            old_protect,
            &mut ignored,
        );
    }
    result
}

pub fn apply(process_id: u32) -> StatusReport {
    if pe::machine_for_current_arch() == 0 {
        return StatusReport::unsupported_architecture(pe::arch_name());
    }
    let base = match find_shell32_base(process_id) {
        ModuleLookup::Found(base) => base,
        ModuleLookup::ProcessMissing => return StatusReport::explorer_exited(),
        ModuleLookup::Shell32Missing => return StatusReport::shell32_missing(),
    };
    let (rva, resolution) = match resolve_watermark_rva() {
        Ok(value) => value,
        Err(err) => return StatusReport::apply_failed(err),
    };
    let patch = patch_bytes();
    let Some(address) = base.checked_add(rva as u64) else {
        return StatusReport::apply_failed(loc::t("PatcherRestoreRvaOutOfRange").to_string());
    };
    let handle = match open_explorer(process_id) {
        Ok(h) => HandleGuard(h),
        Err(err) => return StatusReport::apply_failed(err),
    };
    let mut original = vec![0u8; patch.len()];
    if let Err(err) = read_memory(handle.0, address, &mut original) {
        return StatusReport::apply_failed(err);
    }
    if original == patch {
        let refreshed = refresh_desktop();
        let refresh_text = loc::t(if refreshed {
            "RefreshRequestedClause"
        } else {
            "RefreshUnavailableClause"
        });
        let detail = loc::tf(
            "PatcherAlreadyDisabled",
            &[
                &format!("{:X}", rva),
                &process_id.to_string(),
                &resolution,
                refresh_text,
            ],
        );
        return StatusReport::already_disabled(process_id, detail);
    }
    if original.iter().all(|&b| b == 0x00 || b == 0xCC) {
        return StatusReport::unexpected_code_region();
    }
    if let Err(err) = write_memory_protected(handle.0, address, patch) {
        return StatusReport::apply_failed(err);
    }
    let refreshed = refresh_desktop();
    let refresh_text = loc::t(if refreshed {
        "RefreshRequestedSentence"
    } else {
        "RefreshUnavailableSentence"
    });
    let detail = loc::tf(
        "PatcherApplied",
        &[&process_id.to_string(), &resolution, refresh_text],
    );
    StatusReport::applied(process_id, detail)
}

pub fn restore(process_id: u32) -> StatusReport {
    if pe::machine_for_current_arch() == 0 {
        return StatusReport::unsupported_architecture(pe::arch_name());
    }
    let base = match find_shell32_base(process_id) {
        ModuleLookup::Found(base) => base,
        ModuleLookup::ProcessMissing => return StatusReport::explorer_exited(),
        ModuleLookup::Shell32Missing => return StatusReport::shell32_missing(),
    };
    let (rva, resolution) = match resolve_watermark_rva() {
        Ok(value) => value,
        Err(err) => return StatusReport::restore_failed(err),
    };
    let patch = patch_bytes();
    // Read only the few original bytes at the routine instead of the whole DLL.
    let original = match pe::read_original_bytes_at_rva_file(&shell32_path(), rva, patch.len()) {
        Ok(bytes) => bytes,
        Err(err) => return StatusReport::restore_failed(err),
    };
    let Some(address) = base.checked_add(rva as u64) else {
        return StatusReport::restore_failed(loc::t("PatcherRestoreRvaOutOfRange").to_string());
    };
    let handle = match open_explorer(process_id) {
        Ok(h) => HandleGuard(h),
        Err(err) => return StatusReport::restore_failed(err),
    };
    let mut current = vec![0u8; patch.len()];
    if let Err(err) = read_memory(handle.0, address, &mut current) {
        return StatusReport::restore_failed(err);
    }
    if current == original {
        let refreshed = refresh_desktop();
        let refresh_text = loc::t(if refreshed {
            "RefreshRequestedClause"
        } else {
            "RefreshUnavailableClause"
        });
        let detail = loc::tf(
            "PatcherAlreadyRestored",
            &[
                &format!("{:X}", rva),
                &process_id.to_string(),
                &resolution,
                refresh_text,
            ],
        );
        return StatusReport::already_restored(process_id, detail);
    }
    if current != patch {
        return StatusReport::restore_failed(loc::tf(
            "PatcherRestoreUnexpected",
            &[&process_id.to_string()],
        ));
    }
    if let Err(err) = write_memory_protected(handle.0, address, &original) {
        return StatusReport::restore_failed(err);
    }
    let refreshed = refresh_desktop();
    let refresh_text = loc::t(if refreshed {
        "RefreshRequestedSentence"
    } else {
        "RefreshUnavailableSentence"
    });
    let detail = loc::tf(
        "PatcherRestored",
        &[&process_id.to_string(), &resolution, refresh_text],
    );
    StatusReport::restored(process_id, detail)
}

fn find_desktop_def_view(program_manager: HWND) -> HWND {
    let def_view_class = wide("SHELLDLL_DefView");
    if !program_manager.is_null() {
        let direct =
            unsafe { FindWindowExW(program_manager, ptr::null_mut(), def_view_class.as_ptr(), ptr::null()) };
        if !direct.is_null() {
            return direct;
        }
        let mut child: HWND = ptr::null_mut();
        loop {
            child = unsafe {
                FindWindowExW(program_manager, child, ptr::null(), ptr::null())
            };
            if child.is_null() {
                break;
            }
            let nested = unsafe {
                FindWindowExW(child, ptr::null_mut(), def_view_class.as_ptr(), ptr::null())
            };
            if !nested.is_null() {
                return nested;
            }
        }
    }
    let worker_class = wide("WorkerW");
    let mut worker: HWND = ptr::null_mut();
    loop {
        worker = unsafe { FindWindowExW(ptr::null_mut(), worker, worker_class.as_ptr(), ptr::null()) };
        if worker.is_null() {
            break;
        }
        let view = unsafe {
            FindWindowExW(worker, ptr::null_mut(), def_view_class.as_ptr(), ptr::null())
        };
        if !view.is_null() {
            return view;
        }
    }
    ptr::null_mut()
}

pub fn refresh_desktop() -> bool {
    let progman_class = wide("Progman");
    let progman_title = wide("Program Manager");
    let program_manager = unsafe { FindWindowW(progman_class.as_ptr(), progman_title.as_ptr()) };
    let def_view = find_desktop_def_view(program_manager);
    if program_manager.is_null() && def_view.is_null() {
        return false;
    }
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            ptr::null(),
            ptr::null(),
        );
    }
    let host = if !program_manager.is_null() {
        program_manager
    } else {
        unsafe { GetParent(def_view) }
    };
    if !host.is_null() {
        unsafe {
            RedrawWindow(
                host,
                ptr::null(),
                ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
    }
    if !def_view.is_null() {
        let list_class = wide("SysListView32");
        let desktop_icons = unsafe {
            FindWindowExW(def_view, ptr::null_mut(), list_class.as_ptr(), ptr::null())
        };
        if !desktop_icons.is_null() && unsafe { IsWindowVisible(desktop_icons) } == 0 {
            let target = if !host.is_null() { host } else { program_manager };
            unsafe {
                SendMessageW(target, WM_COMMAND, SHOW_DESKTOP_ICONS_COMMAND, 0);
                SendMessageW(target, WM_COMMAND, SHOW_DESKTOP_ICONS_COMMAND, 0);
            }
        }
    }
    true
}

pub fn apply_now() -> StatusReport {
    match find_explorer_pid() {
        Some(pid) => apply(pid),
        None => StatusReport::explorer_not_running(),
    }
}

pub fn restore_now() -> StatusReport {
    match find_explorer_pid() {
        Some(pid) => restore(pid),
        None => StatusReport::explorer_not_running(),
    }
}

