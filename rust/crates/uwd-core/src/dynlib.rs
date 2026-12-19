use std::ffi::c_void;

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

use crate::winutil::wide;

/// Loads a function pointer dynamically so the binary does not need import
/// libraries for less common system DLLs (version.dll, winbrand.dll) on GNU toolchains.
pub fn load_proc(library: &str, proc_name: &str) -> Option<*const c_void> {
    let lib_w = wide(library);
    let module = unsafe { LoadLibraryW(lib_w.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut name = proc_name.as_bytes().to_vec();
    name.push(0);
    let addr = unsafe { GetProcAddress(module, name.as_ptr()) };
    addr.map(|f| f as *const c_void)
}
