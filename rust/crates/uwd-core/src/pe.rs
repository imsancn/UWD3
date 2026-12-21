use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::i18n as loc;

pub const MACHINE_X64: u16 = 0x8664;
pub const MACHINE_ARM64: u16 = 0xAA64;
const ANCHOR_LENGTH: usize = 24;
const ANCHOR_STEP: usize = 0x20;
const EXECUTABLE_SECTION: u32 = 0x2000_0000;
const DEBUG_DIRECTORY_INDEX: usize = 6;
const EXCEPTION_DIRECTORY_INDEX: usize = 3;

#[derive(Clone, Debug)]
pub struct Section {
    pub rva: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub flags: u32,
}

#[derive(Clone, Debug)]
pub struct ParsedImage<'a> {
    pub bytes: &'a [u8],
    pub machine: u16,
    pub timestamp: u32,
    pub image_size: u32,
    pub exception_rva: u32,
    pub exception_size: u32,
    pub sections: Vec<Section>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Function {
    pub rva: u32,
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdbIdentity {
    pub name: String,
    pub index: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedMatch {
    pub rva: u32,
    pub votes: i32,
    pub runner_up_votes: i32,
    pub function_size: u32,
}

pub fn machine_for_current_arch() -> u16 {
    #[cfg(target_arch = "aarch64")]
    {
        MACHINE_ARM64
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        MACHINE_X64
    }
}

pub fn arch_name() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    {
        "Arm64"
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        "X64"
    }
}

fn rd_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let b = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn rd_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let b = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn rd_i32(bytes: &[u8], offset: usize) -> Option<i32> {
    rd_u32(bytes, offset).map(|v| v as i32)
}

pub fn parse_image(image: &[u8]) -> Result<ParsedImage<'_>, String> {
    if image.len() < 0x40 || image[0] != b'M' || image[1] != b'Z' {
        return Err(loc::t("ResolverInvalidPeFile").to_string());
    }
    let pe = rd_i32(image, 0x3c).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())?;
    if pe < 0 || (pe as usize) > image.len().saturating_sub(24) {
        return Err(loc::t("ResolverInvalidPeHeader").to_string());
    }
    let pe = pe as usize;
    if rd_u32(image, pe) != Some(0x0000_4550) {
        return Err(loc::t("ResolverInvalidPeHeader").to_string());
    }
    let machine = rd_u16(image, pe + 4).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())?;
    let section_count =
        rd_u16(image, pe + 6).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())? as usize;
    let timestamp =
        rd_u32(image, pe + 8).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())?;
    let optional_size = rd_u16(image, pe + 20)
        .ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())? as usize;
    let optional = pe + 24;
    if optional_size < 144
        || optional + optional_size > image.len()
        || rd_u16(image, optional) != Some(0x020b)
    {
        return Err(loc::t("ResolverNotPe32Plus").to_string());
    }
    let section_table = optional + optional_size;
    if section_table + section_count.saturating_mul(40) > image.len() {
        return Err(loc::t("ResolverInvalidSectionTable").to_string());
    }
    let mut sections = Vec::with_capacity(section_count);
    for i in 0..section_count {
        let p = section_table + i * 40;
        sections.push(Section {
            virtual_size: rd_u32(image, p + 8).unwrap_or(0),
            rva: rd_u32(image, p + 12).unwrap_or(0),
            raw_size: rd_u32(image, p + 16).unwrap_or(0),
            raw_offset: rd_u32(image, p + 20).unwrap_or(0),
            flags: rd_u32(image, p + 36).unwrap_or(0),
        });
    }
    let image_size =
        rd_u32(image, optional + 56).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())?;
    let exc = optional + 112 + EXCEPTION_DIRECTORY_INDEX * 8;
    let exception_rva = rd_u32(image, exc).unwrap_or(0);
    let exception_size = rd_u32(image, exc + 4).unwrap_or(0);
    Ok(ParsedImage {
        bytes: image,
        machine,
        timestamp,
        image_size,
        exception_rva,
        exception_size,
        sections,
    })
}

pub fn rva_to_offset(sections: &[Section], rva: u32) -> Option<usize> {
    for section in sections {
        if rva >= section.rva
            && (rva as u64) < section.rva as u64 + section.raw_size as u64
        {
            return Some((rva - section.rva) as usize + section.raw_offset as usize);
        }
    }
    None
}

pub fn read_pdb_identity(image: &[u8], parsed: &ParsedImage<'_>) -> Option<PdbIdentity> {
    let pe = rd_i32(image, 0x3c)? as usize;
    let optional = pe.checked_add(24)?;
    let debug = optional.checked_add(112 + DEBUG_DIRECTORY_INDEX * 8)?;
    let debug_rva = rd_u32(image, debug)?;
    let debug_size = rd_u32(image, debug + 4)?;
    let debug_offset = rva_to_offset(&parsed.sections, debug_rva)?;
    let debug_end = (debug_offset as u64 + debug_size as u64).min(image.len() as u64) as usize;
    let mut offset = debug_offset;
    while offset + 28 <= debug_end {
        if rd_u32(image, offset + 12) == Some(2) {
            let data_size = rd_u32(image, offset + 16)? as usize;
            let data_offset = rd_u32(image, offset + 24)? as usize;
            if data_size >= 25
                && data_offset
                    .checked_add(data_size)
                    .map(|end| end <= image.len())
                    .unwrap_or(false)
                && image[data_offset..data_offset + 4] == *b"RSDS"
            {
                let guid = &image[data_offset + 4..data_offset + 20];
                let age = rd_u32(image, data_offset + 20)?;
                let name_start = data_offset + 24;
                let name_len = data_size - 24;
                let name_slice = &image[name_start..name_start + name_len];
                let name_end = name_slice.iter().position(|&b| b == 0).unwrap_or(name_len);
                let name = String::from_utf8_lossy(&name_slice[..name_end]).to_string();
                let mut guid_text = String::with_capacity(32);
                let d1 = u32::from_le_bytes([guid[0], guid[1], guid[2], guid[3]]);
                let d2 = u16::from_le_bytes([guid[4], guid[5]]);
                let d3 = u16::from_le_bytes([guid[6], guid[7]]);
                guid_text.push_str(&format!("{d1:08X}{d2:04X}{d3:04X}"));
                for b in &guid[8..16] {
                    guid_text.push_str(&format!("{b:02X}"));
                }
                let index = format!("{guid_text}{age:X}");
                return Some(PdbIdentity { name, index });
            }
        }
        offset += 28;
    }
    None
}

pub fn find_function(image: &ParsedImage<'_>, rva: u32) -> Option<Function> {
    let table_offset = rva_to_offset(&image.sections, image.exception_rva)?;
    let table_end =
        (table_offset as u64 + image.exception_size as u64).min(image.bytes.len() as u64) as usize;
    let bytes = image.bytes;
    match image.machine {
        MACHINE_X64 => {
            let mut offset = table_offset;
            while offset + 12 <= table_end {
                let start = rd_u32(bytes, offset)?;
                let end = rd_u32(bytes, offset + 4)?;
                if start == rva && end > start {
                    return Some(Function {
                        rva: start,
                        size: end - start,
                    });
                }
                offset += 12;
            }
        }
        MACHINE_ARM64 => {
            let mut offset = table_offset;
            while offset + 8 <= table_end {
                let start = rd_u32(bytes, offset)?;
                let unwind = rd_u32(bytes, offset + 4)?;
                let flag = unwind & 3;
                let size = if flag == 1 || flag == 2 {
                    ((unwind >> 2) & 0x7ff) * 4
                } else if flag == 0 {
                    let Some(xdata) = rva_to_offset(&image.sections, unwind) else {
                        offset += 8;
                        continue;
                    };
                    if xdata + 4 > bytes.len() {
                        offset += 8;
                        continue;
                    }
                    (rd_u32(bytes, xdata)? & 0x3ffff) * 4
                } else {
                    offset += 8;
                    continue;
                };
                if start == rva && size != 0 {
                    return Some(Function {
                        rva: start,
                        size,
                    });
                }
                offset += 8;
            }
        }
        _ => {}
    }
    None
}

pub fn try_read_identity(
    image: &[u8],
    expected_machine: u16,
) -> Option<(u32, u32)> {
    let parsed = parse_image(image).ok()?;
    if parsed.machine != expected_machine {
        return None;
    }
    Some((parsed.timestamp, parsed.image_size))
}

pub fn validate_resolved_rva(
    image: &[u8],
    expected_machine: u16,
    rva: u64,
    function_size: u32,
) -> bool {
    if rva > u32::MAX as u64 {
        return false;
    }
    let Ok(parsed) = parse_image(image) else {
        return false;
    };
    if parsed.machine != expected_machine {
        return false;
    }
    match find_function(&parsed, rva as u32) {
        Some(function) => {
            function.rva == rva as u32
                && (function_size == 0 || function.size == function_size)
        }
        None => false,
    }
}

/// Maps an RVA to its file offset for restoring the original bytes.
pub fn rva_to_file_offset_for_restore(
    image: &[u8],
    rva: u32,
    length: usize,
) -> Result<usize, String> {
    let err = || loc::t("PatcherRestoreRvaOutOfRange").to_string();
    if image.len() < 0x40 || image[0] != b'M' || image[1] != b'Z' {
        return Err(loc::t("ResolverInvalidPeFile").to_string());
    }
    let pe = rd_i32(image, 0x3c).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())?;
    if pe < 0 || (pe as usize) > image.len().saturating_sub(24) {
        return Err(loc::t("ResolverInvalidPeHeader").to_string());
    }
    let pe = pe as usize;
    if rd_u32(image, pe) != Some(0x0000_4550) {
        return Err(loc::t("ResolverInvalidPeHeader").to_string());
    }
    let section_count = rd_u16(image, pe + 6).ok_or_else(err)? as usize;
    let optional_size = rd_u16(image, pe + 20).ok_or_else(err)? as usize;
    let section_table = pe + 24 + optional_size;
    for i in 0..section_count {
        let section = section_table + i * 40;
        if section + 40 > image.len() {
            break;
        }
        let virtual_size = rd_u32(image, section + 8).unwrap_or(0);
        let virtual_address = rd_u32(image, section + 12).unwrap_or(0);
        let raw_size = rd_u32(image, section + 16).unwrap_or(0);
        let raw_pointer = rd_u32(image, section + 20).unwrap_or(0);
        let span = virtual_size.max(raw_size);
        if rva < virtual_address || rva - virtual_address >= span {
            continue;
        }
        let delta = rva - virtual_address;
        if delta >= raw_size {
            return Err(err());
        }
        let offset = (raw_pointer as u64) + (delta as u64);
        if offset > i32::MAX as u64 || offset + length as u64 > image.len() as u64 {
            return Err(err());
        }
        return Ok(offset as usize);
    }
    Err(err())
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let first = needle[0];
    let len = needle.len();
    if haystack.len() < len {
        return None;
    }
    let mut start = 0usize;
    let last_start = haystack.len() - len;
    while start <= last_start {
        let slice = &haystack[start..=last_start];
        let pos = slice.iter().position(|&b| b == first)?;
        let idx = start + pos;
        if &haystack[idx..idx + len] == needle {
            return Some(idx);
        }
        start = idx + 1;
    }
    None
}

pub fn find_validated_match(
    reference_image: &[u8],
    reference_body_offset: usize,
    reference_size: u32,
    current_image: &[u8],
    current: &ParsedImage<'_>,
) -> Option<ValidatedMatch> {
    let reference_size = reference_size as usize;
    if reference_body_offset
        .checked_add(reference_size)
        .map(|end| end > reference_image.len())
        .unwrap_or(true)
    {
        return None;
    }
    let mut votes: HashMap<u32, i32> = HashMap::new();
    let mut seen = [false; 256];
    let mut anchor_offset = 0usize;
    while anchor_offset + ANCHOR_LENGTH <= reference_size {
        {
            let anchor = &reference_image
                [reference_body_offset + anchor_offset..reference_body_offset + anchor_offset + ANCHOR_LENGTH];
            seen.fill(false);
            let mut zero_count = 0;
            let mut distinct = 0;
            for &value in anchor {
                if value == 0 {
                    zero_count += 1;
                }
                if !seen[value as usize] {
                    seen[value as usize] = true;
                    distinct += 1;
                }
            }
            if zero_count <= 6 && distinct >= 10 {
                for section in current
                    .sections
                    .iter()
                    .filter(|s| (s.flags & EXECUTABLE_SECTION) != 0)
                {
                    let start = section.raw_offset as usize;
                    let end = (section.raw_offset as u64 + section.raw_size as u64)
                        .min(current_image.len() as u64) as usize;
                    if start >= end || end > current_image.len() || end - start < ANCHOR_LENGTH {
                        continue;
                    }
                    let mut search_start = start;
                    while search_start + ANCHOR_LENGTH <= end {
                        let Some(found_rel) =
                            find_subslice(&current_image[search_start..end], anchor)
                        else {
                            break;
                        };
                        let found_at = search_start + found_rel;
                        let anchor_rva = section.rva as i64 + (found_at - start) as i64;
                        let candidate = anchor_rva - anchor_offset as i64;
                        if candidate >= 0 && candidate <= u32::MAX as i64 {
                            *votes.entry(candidate as u32).or_insert(0) += 1;
                        }
                        search_start = found_at + 1;
                    }
                }
            }
        }
        anchor_offset += ANCHOR_STEP;
    }
    if votes.is_empty() {
        return None;
    }
    let mut ranked: Vec<(u32, i32)> = votes.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));
    let best = ranked[0];
    let runner_up = ranked.get(1).map(|v| v.1).unwrap_or(0);
    match find_function(current, best.0) {
        Some(function) => Some(ValidatedMatch {
            rva: best.0,
            votes: best.1,
            runner_up_votes: runner_up,
            function_size: function.size,
        }),
        None => Some(ValidatedMatch {
            rva: best.0,
            votes: best.1,
            runner_up_votes: runner_up,
            function_size: 0,
        }),
    }
}


// ---- File-backed helpers (avoid reading the whole 8 MB shell32.dll on startup) ----

#[derive(Clone, Debug)]
pub struct FileImageHeader {
    pub machine: u16,
    pub timestamp: u32,
    pub image_size: u32,
    pub exception_rva: u32,
    pub exception_size: u32,
    pub sections: Vec<Section>,
}

fn read_header_from_file(file: &mut File) -> Result<FileImageHeader, String> {
    let mut prefix = [0u8; 0x40];
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    file.read_exact(&mut prefix).map_err(|e| e.to_string())?;
    if prefix[0] != b'M' || prefix[1] != b'Z' {
        return Err(loc::t("ResolverInvalidPeFile").to_string());
    }
    let pe = rd_i32(&prefix, 0x3c).ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())?;
    if pe < 0 {
        return Err(loc::t("ResolverInvalidPeHeader").to_string());
    }
    let pe = pe as usize;
    let fixed_end = (pe + 24).max(0x40);
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut fixed = vec![0u8; fixed_end];
    file.read_exact(&mut fixed).map_err(|e| e.to_string())?;
    let optional_size = rd_u16(&fixed, pe + 20)
        .ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())? as usize;
    let section_count = rd_u16(&fixed, pe + 6)
        .ok_or_else(|| loc::t("ResolverInvalidPeHeader").to_string())? as usize;
    let header_end = pe + 24 + optional_size + section_count * 40;
    let mut header = vec![0u8; header_end];
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    file.read_exact(&mut header).map_err(|e| e.to_string())?;
    let parsed = parse_image(&header)?;
    Ok(FileImageHeader {
        machine: parsed.machine,
        timestamp: parsed.timestamp,
        image_size: parsed.image_size,
        exception_rva: parsed.exception_rva,
        exception_size: parsed.exception_size,
        sections: parsed.sections.clone(),
    })
}

pub fn read_image_header(path: &Path) -> Result<FileImageHeader, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    read_header_from_file(&mut file)
}

fn read_file_at(file: &mut File, offset: u64, buffer: &mut [u8]) -> bool {
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return false;
    }
    file.read_exact(buffer).is_ok()
}

fn validate_rva_in_header(
    file: &mut File,
    header: &FileImageHeader,
    expected_machine: u16,
    rva: u64,
    function_size: u32,
) -> bool {
    if rva > u32::MAX as u64 || header.machine != expected_machine {
        return false;
    }
    let rva = rva as u32;
    let Some(table_offset) = rva_to_offset(&header.sections, header.exception_rva) else {
        return false;
    };
    let table_size = header.exception_size as usize;
    if table_size == 0 || table_size > 16 * 1024 * 1024 {
        return false;
    }
    let mut table = vec![0u8; table_size];
    if !read_file_at(file, table_offset as u64, &mut table) {
        return false;
    }
    match header.machine {
        MACHINE_X64 => {
            let mut off = 0usize;
            while off + 12 <= table.len() {
                let start = rd_u32(&table, off).unwrap_or(0);
                let end = rd_u32(&table, off + 4).unwrap_or(0);
                if start == rva && end > start {
                    let size = end - start;
                    return function_size == 0 || size == function_size;
                }
                off += 12;
            }
            false
        }
        MACHINE_ARM64 => {
            let mut off = 0usize;
            while off + 8 <= table.len() {
                let start = rd_u32(&table, off).unwrap_or(0);
                if start == rva {
                    let unwind = rd_u32(&table, off + 4).unwrap_or(0);
                    let flag = unwind & 3;
                    let size = if flag == 1 || flag == 2 {
                        ((unwind >> 2) & 0x7ff) * 4
                    } else if flag == 0 {
                        let Some(xdata) = rva_to_offset(&header.sections, unwind) else {
                            return false;
                        };
                        let mut raw = [0u8; 4];
                        if !read_file_at(file, xdata as u64, &mut raw) {
                            return false;
                        }
                        (u32::from_le_bytes(raw) & 0x3ffff) * 4
                    } else {
                        return false;
                    };
                    return size != 0 && (function_size == 0 || size == function_size);
                }
                off += 8;
            }
            false
        }
        _ => false,
    }
}

/// Fast path for a saved resolution: opens the DLL once, checks the PE stamp and
/// validates the function entry from the exception directory (~300 KB read).
pub fn validate_saved_resolution_file(
    path: &Path,
    expected_machine: u16,
    expected_timestamp: u32,
    expected_image_size: u32,
    rva: u64,
    function_size: u32,
) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let Ok(header) = read_header_from_file(&mut file) else {
        return false;
    };
    if header.machine != expected_machine
        || header.timestamp != expected_timestamp
        || header.image_size != expected_image_size
    {
        return false;
    }
    validate_rva_in_header(&mut file, &header, expected_machine, rva, function_size)
}

/// Reads only the PE header + `[rva, rva + length)` from the on-disk image.
pub fn read_original_bytes_at_rva_file(
    path: &Path,
    rva: u32,
    length: usize,
) -> Result<Vec<u8>, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let header = read_header_from_file(&mut file)?;
    let bad = || loc::t("PatcherRestoreRvaOutOfRange").to_string();
    for section in &header.sections {
        let span = section.virtual_size.max(section.raw_size);
        if rva < section.rva || rva - section.rva >= span {
            continue;
        }
        let delta = rva - section.rva;
        if delta >= section.raw_size {
            return Err(bad());
        }
        let offset = section.raw_offset as u64 + delta as u64;
        let mut data = vec![0u8; length];
        if !read_file_at(&mut file, offset, &mut data) {
            return Err(bad());
        }
        return Ok(data);
    }
    Err(bad())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_format_matches_dotnet() {
        let guid: [u8; 16] = [
            0x78, 0x56, 0x34, 0x12, 0xbc, 0x9a, 0xf0, 0xde, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66,
            0x77, 0x88,
        ];
        let mut text = String::new();
        let d1 = u32::from_le_bytes([guid[0], guid[1], guid[2], guid[3]]);
        let d2 = u16::from_le_bytes([guid[4], guid[5]]);
        let d3 = u16::from_le_bytes([guid[6], guid[7]]);
        text.push_str(&format!("{d1:08X}{d2:04X}{d3:04X}"));
        for b in &guid[8..16] {
            text.push_str(&format!("{b:02X}"));
        }
        assert_eq!(text, "123456789ABCDEF01122334455667788");
    }

    #[test]
    fn rva_mapping_respects_raw_size() {
        let sections = vec![Section {
            rva: 0x1000,
            virtual_size: 0x3000,
            raw_offset: 0x400,
            raw_size: 0x2000,
            flags: 0,
        }];
        assert_eq!(rva_to_offset(&sections, 0x1000), Some(0x400));
        assert_eq!(rva_to_offset(&sections, 0x2fff), Some(0x23ff));
        assert_eq!(rva_to_offset(&sections, 0x3000), None);
    }
}
