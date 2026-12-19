use std::ffi::c_void;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use flate2::read::GzDecoder;
use serde_json::Value;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::diagnostics;
use crate::http;
use crate::i18n as loc;
use crate::pe::{self, ParsedImage};
use crate::winutil::{data_dir, last_error, wide};

const MIN_VOTES: i32 = 8;
const MAX_IMAGE_SIZE_DIFFERENCE: u64 = 0x40_0000;
const MAX_FILE_SIZE_DIFFERENCE: u64 = 8 * 1024 * 1024;
const SYMOPT_UNDNAME: u32 = 0x0000_0002;
const SYMOPT_DEFERRED_LOADS: u32 = 0x0000_0004;
const SYMOPT_NO_PROMPTS: u32 = 0x0008_0000;
const MAX_SYMBOL_NAME_CHARS: usize = 512;

static NEXT_SYNTHETIC_BASE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct ResolvedWatermark {
    pub rva: u32,
    pub function_size: u32,
    pub resolution: String,
}

#[derive(Clone, Debug)]
pub struct ResolveOutcome {
    pub resolved: Option<ResolvedWatermark>,
    pub diagnostic: String,
}

#[derive(Clone, Debug)]
struct Reference {
    build: u32,
    revision: u32,
    timestamp: u32,
    image_size: u32,
}

pub fn references_cache_dir() -> PathBuf {
    data_dir().join("Symbols").join("references")
}

pub fn try_resolve(image_path: &Path, current_image: &[u8], machine: u16) -> ResolveOutcome {
    if machine == 0 {
        return ResolveOutcome {
            resolved: None,
            diagnostic: loc::tf("ResolverUnsupportedArchitecture", &[pe::arch_name()]),
        };
    }
    let current = match pe::parse_image(current_image) {
        Ok(parsed) => parsed,
        Err(err) => {
            return ResolveOutcome {
                resolved: None,
                diagnostic: err,
            }
        }
    };
    if current.machine != machine {
        return ResolveOutcome {
            resolved: None,
            diagnostic: loc::tf(
                "ResolverArchitectureMismatch",
                &[
                    &format!("0x{:04X}", current.machine),
                    &format!("0x{machine:04X}"),
                ],
            ),
        };
    }

    let cache = references_cache_dir();
    let _ = fs::create_dir_all(&cache);
    let mut exact_pdb_issue = loc::t("ResolverNoUsablePdbIdentity").to_string();
    match resolve_exact(&cache, current_image, &current, machine) {
        Ok(Some(resolved)) => {
            return ResolveOutcome {
                resolved: Some(resolved),
                diagnostic: String::new(),
            }
        }
        Ok(None) => {}
        Err(issue) => exact_pdb_issue = issue,
    }

    let current_build = file_build_part(image_path);
    let references = match get_references(
        current_build,
        machine,
        current.image_size,
        current_image.len() as u64,
    ) {
        Ok(refs) => refs,
        Err(err) => {
            let diagnostic = loc::tf(
                "ResolverDiagnosticJoin",
                &[
                    &exact_pdb_issue,
                    &loc::tf("ResolverNeighborIndexFailed", &["Error", &err]),
                ],
            );
            return ResolveOutcome {
                resolved: None,
                diagnostic,
            };
        }
    };

    let mut neighbor_issue = loc::t("ResolverNoNeighborPassed").to_string();
    for reference in references.iter().take(12) {
        match try_neighbor(&cache, current_image, &current, machine, reference) {
            Ok(Some(resolved)) => {
                return ResolveOutcome {
                    resolved: Some(resolved),
                    diagnostic: String::new(),
                }
            }
            Ok(None) => {}
            Err(err) => {
                neighbor_issue = loc::tf("ResolverNeighborPdbLookupFailed", &["Error", &err]);
            }
        }
    }
    let diagnostic = loc::tf("ResolverDiagnosticJoin", &[&exact_pdb_issue, &neighbor_issue]);
    ResolveOutcome {
        resolved: None,
        diagnostic,
    }
}

fn resolve_exact(
    cache: &Path,
    current_image: &[u8],
    current: &ParsedImage<'_>,
    machine: u16,
) -> Result<Option<ResolvedWatermark>, String> {
    let Some(identity) = pe::read_pdb_identity(current_image, current) else {
        return Ok(None);
    };
    let exact_path = cache.join(format!("shell32-{}-{machine:04X}.pdb", identity.index));
    let url = format!(
        "https://msdl.microsoft.com/download/symbols/{}/{}/{}",
        identity.name, identity.index, identity.name
    );
    if let Err(err) = download_cached(&url, &exact_path) {
        return Err(loc::tf("ResolverExactPdbLookupFailed", &["Download", &err]));
    }
    let symbol = match read_painter_symbol(&exact_path) {
        Ok(s) => s,
        Err(err) => return Err(loc::tf("ResolverExactPdbLookupFailed", &["DbgHelp", &err])),
    };
    let Some(symbol) = symbol else {
        return Err(loc::t("ResolverExactPdbMissingSymbol").to_string());
    };
    let Some(function) = pe::find_function(current, symbol.0) else {
        return Err(loc::tf(
            "ResolverExactPdbSymbolNotFunction",
            &[&format!("{:X}", symbol.0)],
        ));
    };
    if function.rva == symbol.0 {
        diagnostics::write(&format!(
            "Exact PDB symbol resolved at RVA 0x{:X} (size 0x{:X}).",
            function.rva, function.size
        ));
        return Ok(Some(ResolvedWatermark {
            rva: function.rva,
            function_size: function.size,
            resolution: loc::tf("ResolverMatchedExact", &[&format!("{:X}", function.size)]),
        }));
    }
    Err(loc::tf(
        "ResolverExactPdbSymbolNotFunction",
        &[&format!("{:X}", symbol.0)],
    ))
}

fn try_neighbor(
    cache: &Path,
    current_image: &[u8],
    current: &ParsedImage<'_>,
    machine: u16,
    reference: &Reference,
) -> Result<Option<ResolvedWatermark>, String> {
    let label = format!("{}.{}", reference.build, reference.revision);
    let dll_index = format!("{:08X}{:x}", reference.timestamp, reference.image_size);
    let reference_path = cache.join(format!("shell32-{label}-{machine:04X}.dll"));
    let url = format!(
        "https://msdl.microsoft.com/download/symbols/shell32.dll/{dll_index}/shell32.dll"
    );
    let reference_image = download_cached(&url, &reference_path)?;
    let reference_pe = pe::parse_image(&reference_image)?;
    if reference_pe.machine != machine
        || reference_pe.image_size != reference.image_size
        || reference_pe.timestamp != reference.timestamp
        || (reference_pe.image_size as i64 - current.image_size as i64).unsigned_abs()
            > MAX_IMAGE_SIZE_DIFFERENCE
    {
        return Ok(None);
    }
    let Some(pdb_identity) = pe::read_pdb_identity(&reference_image, &reference_pe) else {
        return Ok(None);
    };
    let pdb_path = cache.join(format!("shell32-{label}-{machine:04X}.pdb"));
    let pdb_url = format!(
        "https://msdl.microsoft.com/download/symbols/{}/{}/{}",
        pdb_identity.name, pdb_identity.index, pdb_identity.name
    );
    download_cached(&pdb_url, &pdb_path)?;
    let Some(symbol) = read_painter_symbol(&pdb_path)? else {
        return Ok(None);
    };
    let Some(reference_function) = pe::find_function(&reference_pe, symbol.0) else {
        return Ok(None);
    };
    if reference_function.rva != symbol.0 {
        return Ok(None);
    }
    let Some(body_offset) = pe::rva_to_offset(&reference_pe.sections, reference_function.rva)
    else {
        return Ok(None);
    };
    if (body_offset as u64) + (reference_function.size as u64) > reference_image.len() as u64 {
        return Ok(None);
    }
    let Some(matched) = pe::find_validated_match(
        &reference_image,
        body_offset,
        reference_function.size,
        current_image,
        current,
    ) else {
        return Ok(None);
    };
    if matched.votes >= MIN_VOTES
        && matched.votes > matched.runner_up_votes * 2
        && matched.function_size == reference_function.size
    {
        diagnostics::write(&format!(
            "Neighbor PDB {} resolved RVA 0x{:X} with {} anchors (size 0x{:X}).",
            label, matched.rva, matched.votes, matched.function_size
        ));
        return Ok(Some(ResolvedWatermark {
            rva: matched.rva,
            function_size: matched.function_size,
            resolution: loc::tf(
                "ResolverMatchedNeighbor",
                &[
                    &label,
                    &matched.votes.to_string(),
                    &format!("{:X}", matched.function_size),
                ],
            ),
        }));
    }
    Ok(None)
}

pub fn download_cached(url: &str, path: &Path) -> Result<Vec<u8>, String> {
    if let Ok(cached) = fs::read(path) {
        if cached.len() > 4096 {
            return Ok(cached);
        }
    }
    let data = http::get(url)?;
    if data.len() <= 4096 {
        return Err(loc::t("ResolverReferenceFileTooSmall").to_string());
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let temp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    fs::write(&temp, &data).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(path);
    fs::rename(&temp, path).map_err(|e| e.to_string())?;
    Ok(data)
}

fn get_references(
    current_build: u32,
    machine: u16,
    current_image_size: u32,
    current_file_size: u64,
) -> Result<Vec<Reference>, String> {
    let mut filename_hash: u32 = 5381;
    for ch in b"shell32.dll" {
        filename_hash = filename_hash.wrapping_mul(33).wrapping_add(*ch as u32);
    }
    let suffix = format!("{:02x}", filename_hash & 0xff);
    let index_url = format!(
        "https://m417z.com/winbindex-data-insider/by_filename_compressed/{suffix}/shell32.dll.json.gz"
    );
    let compressed = http::get(&index_url)?;
    let mut decoder = GzDecoder::new(compressed.as_slice());
    let mut json_bytes = Vec::new();
    decoder
        .read_to_end(&mut json_bytes)
        .map_err(|e| format!("gzip: {e}"))?;
    let document: Value = serde_json::from_slice(&json_bytes).map_err(|e| e.to_string())?;
    let root = document
        .as_object()
        .ok_or_else(|| "invalid WinbIndex root".to_string())?;
    let mut references = Vec::new();
    for (_key, entry) in root {
        let Some(file_info) = entry.get("fileInfo") else {
            continue;
        };
        let machine_type = file_info
            .get("machineType")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u16;
        if machine_type != machine {
            continue;
        }
        let Some(version) = file_info.get("version").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some((build, revision)) = parse_insider_version(version) else {
            continue;
        };
        if build >= current_build {
            continue;
        }
        let timestamp = file_info
            .get("timestamp")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        if !file_info.get("timestamp").is_some() {
            continue;
        }
        let Some(image_size) = file_info.get("virtualSize").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(file_size) = file_info.get("size").and_then(|v| v.as_u64()) else {
            continue;
        };
        if file_size > u32::MAX as u64 {
            continue;
        }
        let image_size = image_size.min(u32::MAX as u64) as u32;
        if (image_size as i64 - current_image_size as i64).unsigned_abs()
            > MAX_IMAGE_SIZE_DIFFERENCE
            || (file_size as i64 - current_file_size as i64).unsigned_abs()
                > MAX_FILE_SIZE_DIFFERENCE
        {
            continue;
        }
        references.push(Reference {
            build,
            revision,
            timestamp,
            image_size,
        });
    }
    references.sort_by(|a, b| {
        b.build
            .cmp(&a.build)
            .then_with(|| b.revision.cmp(&a.revision))
            .then_with(|| {
                (a.image_size as i64 - current_image_size as i64)
                    .unsigned_abs()
                    .cmp(&(b.image_size as i64 - current_image_size as i64).unsigned_abs())
            })
    });
    Ok(references)
}

fn parse_insider_version(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    if parts.next()? != "10" || parts.next()? != "0" {
        return None;
    }
    let build: u32 = parts.next()?.parse().ok()?;
    let revision_part = parts.next()?;
    let digits: String = revision_part
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let revision: u32 = digits.parse().ok()?;
    Some((build, revision))
}

// ---- DbgHelp PDB public-symbol lookup -------------------------------------

type SymEnumSymbolsProc =
    Option<unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32>;

#[link(name = "dbghelp")]
extern "system" {
    fn SymInitializeW(
        hprocess: *mut c_void,
        usersearchpath: *const u16,
        invadeprocess: i32,
    ) -> i32;
    fn SymSetOptions(symoptions: u32) -> u32;
    fn SymLoadModuleExW(
        hprocess: *mut c_void,
        hfile: *mut c_void,
        imagename: *const u16,
        modulename: *const u16,
        baseofdll: u64,
        dllsize: u32,
        data: *const c_void,
        flags: u32,
    ) -> u64;
    fn SymEnumSymbolsW(
        hprocess: *mut c_void,
        baseofdll: u64,
        mask: *const u16,
        enumsymbolscallback: SymEnumSymbolsProc,
        usercontext: *mut c_void,
    ) -> i32;
    fn SymCleanup(hprocess: *mut c_void) -> i32;
}

#[repr(C)]
struct EnumContext {
    found: Option<(u32, u32)>,
}

unsafe fn read_ptr_u32(base: *const u8, offset: usize) -> u32 {
    let mut b = [0u8; 4];
    std::ptr::copy_nonoverlapping(base.add(offset), b.as_mut_ptr(), 4);
    u32::from_le_bytes(b)
}

unsafe fn read_ptr_u64(base: *const u8, offset: usize) -> u64 {
    let mut b = [0u8; 8];
    std::ptr::copy_nonoverlapping(base.add(offset), b.as_mut_ptr(), 8);
    u64::from_le_bytes(b)
}

unsafe extern "system" fn enum_symbols_callback(
    symbol_ptr: *mut c_void,
    _symbol_size: u32,
    user_context: *mut c_void,
) -> i32 {
    if symbol_ptr.is_null() || user_context.is_null() {
        return 1;
    }
    let base = symbol_ptr as *const u8;
    let tag = read_ptr_u32(base, 72);
    if tag != 5 && tag != 10 {
        return 1;
    }
    let mod_base = read_ptr_u64(base, 32);
    let size = read_ptr_u32(base, 28);
    let address = read_ptr_u64(base, 56);
    if address < mod_base || address - mod_base > u32::MAX as u64 {
        return 1;
    }
    let name_ptr = base.add(84) as *const u16;
    let mut name = String::new();
    for i in 0..MAX_SYMBOL_NAME_CHARS {
        let ch = *name_ptr.add(i);
        if ch == 0 {
            break;
        }
        if ch > 0x7f {
            name.push('?');
        } else {
            name.push(ch as u8 as char);
        }
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with("cdesktopwatermark::s_desktopbuildpaint") {
        let ctx = &mut *(user_context as *mut EnumContext);
        ctx.found = Some(((address - mod_base) as u32, size));
        return 0;
    }
    1
}

fn read_painter_symbol(pdb_path: &Path) -> Result<Option<(u32, u32)>, String> {
    let process = unsafe { GetCurrentProcess() };
    let ok = unsafe { SymInitializeW(process, std::ptr::null(), 0) };
    if ok == 0 {
        let code = last_error();
        return Err(loc::tf("ResolverDbgHelpInitFailed", &[&code.to_string()]));
    }
    struct CleanupGuard(*mut c_void);
    impl Drop for CleanupGuard {
        fn drop(&mut self) {
            unsafe {
                SymCleanup(self.0);
            }
        }
    }
    let _guard = CleanupGuard(process);

    unsafe {
        SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS | SYMOPT_NO_PROMPTS);
    }
    let count = NEXT_SYNTHETIC_BASE.fetch_add(1, Ordering::SeqCst) + 1;
    let base_address = 0x1000_0000u64.wrapping_add(count.wrapping_mul(0x1000_0000));
    let path_w = wide(&pdb_path.to_string_lossy());
    let module = unsafe {
        SymLoadModuleExW(
            process,
            std::ptr::null_mut(),
            path_w.as_ptr(),
            std::ptr::null(),
            base_address,
            0,
            std::ptr::null(),
            0,
        )
    };
    if module == 0 {
        return Ok(None);
    }
    let mask = wide("*DesktopBuildPaint*");
    let mut context = EnumContext { found: None };
    unsafe {
        SymEnumSymbolsW(
            process,
            module,
            mask.as_ptr(),
            Some(enum_symbols_callback),
            &mut context as *mut EnumContext as *mut c_void,
        );
    }
    Ok(context.found)
}

// ---- Version resource ------------------------------------------------------

use std::sync::LazyLock;

type FnGetFileVersionInfoSizeW = unsafe extern "system" fn(*const u16, *mut u32) -> u32;
type FnGetFileVersionInfoW =
    unsafe extern "system" fn(*const u16, u32, u32, *mut c_void) -> i32;
type FnVerQueryValueW =
    unsafe extern "system" fn(*const c_void, *const u16, *mut *mut c_void, *mut u32) -> i32;

struct VersionProcs {
    size: FnGetFileVersionInfoSizeW,
    info: FnGetFileVersionInfoW,
    query: FnVerQueryValueW,
}

static VERSION_PROCS: LazyLock<Option<VersionProcs>> = LazyLock::new(|| unsafe {
    let size = crate::dynlib::load_proc("version.dll", "GetFileVersionInfoSizeW")?;
    let info = crate::dynlib::load_proc("version.dll", "GetFileVersionInfoW")?;
    let query = crate::dynlib::load_proc("version.dll", "VerQueryValueW")?;
    Some(VersionProcs {
        size: std::mem::transmute::<*const c_void, FnGetFileVersionInfoSizeW>(size),
        info: std::mem::transmute::<*const c_void, FnGetFileVersionInfoW>(info),
        query: std::mem::transmute::<*const c_void, FnVerQueryValueW>(query),
    })
});

pub fn file_build_part(path: &Path) -> u32 {
    let Some(procs) = VERSION_PROCS.as_ref() else {
        return 0;
    };
    let path_w = wide(&path.to_string_lossy());
    let mut handle = 0u32;
    let size = unsafe { (procs.size)(path_w.as_ptr(), &mut handle) };
    if size == 0 {
        return 0;
    }
    let mut data = vec![0u8; size as usize];
    let ok = unsafe {
        (procs.info)(
            path_w.as_ptr(),
            0,
            size,
            data.as_mut_ptr() as *mut c_void,
        )
    };
    if ok == 0 {
        return 0;
    }
    let sub = wide("\\");
    let mut ptr: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    let ok = unsafe {
        (procs.query)(
            data.as_ptr() as *const c_void,
            sub.as_ptr(),
            &mut ptr,
            &mut len,
        )
    };
    if ok == 0 || ptr.is_null() || len < 16 {
        return 0;
    }
    let base = ptr as *const u32;
    let file_version_ls = unsafe { *base.add(3) };
    (file_version_ls >> 16) & 0xFFFF
}
