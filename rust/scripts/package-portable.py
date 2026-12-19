#!/usr/bin/env python3
"""Build a portable, self-contained UWD3 2.0 executable.

1. Runs `cargo build --release --bin uwd` in the Rust workspace.
2. Injects an RT_GROUP_ICON/RT_ICON resource (from Assets/UWD3.ico) and a
   VS_VERSION_INFO resource into the PE, so Explorer, shortcuts and file
   properties show the proper UWD3 identity without any external files.
3. Writes rust/dist/UWD3-<version>-win-x64.exe and SHA256SUMS.txt.
"""
from __future__ import annotations

import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST_DIR = ROOT / "rust"
ASSETS = ROOT / "Assets"
DIST = RUST_DIR / "dist"


def align(value: int, alignment: int) -> int:
    return (value + alignment - 1) // alignment * alignment


def read_version() -> str:
    text = (RUST_DIR / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.M)
    if not match:
        raise SystemExit("workspace version not found in rust/Cargo.toml")
    return match.group(1)


def build_cargo() -> Path:
    cargo = shutil.which("cargo")
    if not cargo:
        candidate = Path.home() / ".cargo" / "bin" / "cargo.exe"
        if candidate.exists():
            cargo = str(candidate)
    if not cargo:
        raise SystemExit("cargo not found on PATH")
    print(f"[build] {cargo} build --release --bin uwd")
    subprocess.run([cargo, "build", "--release", "--bin", "uwd"], cwd=RUST_DIR, check=True)
    exe = RUST_DIR / "target" / "release" / "uwd.exe"
    if not exe.exists():
        raise SystemExit(f"missing build output: {exe}")
    return exe


# ---- Version info resource -------------------------------------------------

def version_node(key: str, value: bytes, value_len: int, wtype: int, children: list[bytes]) -> bytes:
    key_bytes = key.encode("utf-16le") + b"\x00\x00"
    body = bytearray(key_bytes)
    while (6 + len(body)) % 4:
        body.append(0)
    body.extend(value)
    while (6 + len(body)) % 4:
        body.append(0)
    for child in children:
        body.extend(child)
    while (6 + len(body)) % 4:
        body.append(0)
    total = 6 + len(body)
    return struct.pack("<HHH", total, value_len, wtype) + bytes(body)


def build_version_resource(version: str) -> bytes:
    parts = [int(p) for p in version.split(".")]
    while len(parts) < 4:
        parts.append(0)
    ms = (parts[0] << 16) | parts[1]
    ls = (parts[2] << 16) | parts[3]
    fixed = struct.pack(
        "<IIIIIIIIIIIII",
        0xFEEF04BD,          # dwSignature
        0x00010000,          # dwStrucVersion
        ms,                  # dwFileVersionMS
        ls,                  # dwFileVersionLS
        ms,                  # dwProductVersionMS
        ls,                  # dwProductVersionLS
        0x3F,                # dwFileFlagsMask
        0,                   # dwFileFlags
        0x00040004,          # dwFileOS = VOS_NT_WINDOWS32
        1,                   # dwFileType = VFT_APP
        0,                   # dwFileSubtype
        0,                   # dwFileDateMS
        0,                   # dwFileDateLS
    )

    def string_entry(name: str, value: str) -> bytes:
        encoded = (value + "\x00").encode("utf-16le")
        return version_node(name, encoded, len(value) + 1, 1, [])

    strings = [
        ("CompanyName", "imsancn"),
        ("FileDescription", "Universal Watermark Disabler 3"),
        ("FileVersion", f"{version}.0"),
        ("InternalName", "uwd"),
        ("LegalCopyright", "AGPL-3.0 · UWD3 by @imsancn"),
        ("OriginalFilename", "UWD3.exe"),
        ("ProductName", "Universal Watermark Disabler 3"),
        ("ProductVersion", f"{version}.0"),
    ]
    string_table = version_node(
        "040904B0",
        b"",
        0,
        1,
        [string_entry(k, v) for k, v in strings],
    )
    string_file_info = version_node("StringFileInfo", b"", 0, 1, [string_table])
    translation = version_node("Translation", struct.pack("<I", 0x04B00409), 4, 0, [])  # 0x0409, 1200
    var_file_info = version_node("VarFileInfo", b"", 0, 1, [translation])
    return version_node("VS_VERSION_INFO", fixed, len(fixed), 0, [string_file_info, var_file_info])


# ---- Resource tree builder -------------------------------------------------

class Data:
    def __init__(self, data: bytes, codepage: int = 0):
        self.data = data
        self.codepage = codepage


def build_rsrc(icon_bytes: bytes, version: str, rsrc_rva: int) -> bytes:
    if len(icon_bytes) < 6:
        raise SystemExit("invalid icon file")
    _reserved, _type, count = struct.unpack_from("<HHH", icon_bytes, 0)
    icons: list[tuple[int, int, int, int, int, int, bytes]] = []
    for i in range(count):
        w, h, colors, res, planes, bits, size, offset = struct.unpack_from(
            "<BBBBHHII", icon_bytes, 6 + i * 16
        )
        icons.append((w, h, colors, res, planes, bits, icon_bytes[offset:offset + size]))

    group = bytearray(struct.pack("<HHH", 0, 1, count))
    for i, (w, h, colors, res, planes, bits, data) in enumerate(icons, start=1):
        group.extend(struct.pack("<BBBBHHIH", w, h, colors, res, planes, bits, len(data), i))

    buf = bytearray()
    data_entries: list[tuple[int, int, int, int]] = []
    blob_buf = bytearray()

    def add_data(data: bytes, codepage: int) -> int:
        while len(blob_buf) % 4:
            blob_buf.append(0)
        blob_offset = len(blob_buf)
        blob_buf.extend(data)
        entry_pos = len(buf)
        buf.extend(b"\x00" * 16)
        data_entries.append((entry_pos, blob_offset, len(data), codepage))
        return entry_pos

    def write_dir(items) -> int:
        items = sorted(items, key=lambda item: item[0])
        dir_pos = len(buf)
        buf.extend(b"\x00" * 16)
        buf.extend(b"\x00" * (8 * len(items)))
        struct.pack_into("<IIHHHH", buf, dir_pos, 0, 0, 0, 0, 0, len(items))
        for index, (rid, child) in enumerate(items):
            entry_off = dir_pos + 16 + index * 8
            struct.pack_into("<I", buf, entry_off, rid)
            if isinstance(child, Data):
                offset = add_data(child.data, child.codepage)
            else:
                # High bit marks a pointer to a subdirectory; plain offsets point at data entries.
                offset = write_dir(child) | 0x80000000
            struct.pack_into("<I", buf, entry_off + 4, offset)
        return dir_pos

    icon_ids = [(i, [(0x0409, Data(data))]) for i, (*_, data) in enumerate(icons, start=1)]
    root = [
        (3, icon_ids),  # RT_ICON
        (14, [(1, [(0x0409, Data(bytes(group)))])]),  # RT_GROUP_ICON
        (16, [(1, [(0x0409, Data(build_version_resource(version), 1200))])]),  # RT_VERSION
    ]
    write_dir(root)
    while len(buf) % 4:
        buf.append(0)
    blob_start = len(buf)
    for entry_pos, blob_offset, size, codepage in data_entries:
        struct.pack_into(
            "<IIII",
            buf,
            entry_pos,
            rsrc_rva + blob_start + blob_offset,
            size,
            codepage,
            0,
        )
    buf.extend(blob_buf)
    while len(buf) % 4:
        buf.append(0)
    return bytes(buf)


# ---- PE patching -----------------------------------------------------------

def inject_resources(pe_bytes: bytes, icon_bytes: bytes, version: str) -> bytes:
    data = bytearray(pe_bytes)
    if data[0:2] != b"MZ":
        raise SystemExit("not a PE file")
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\x00\x00":
        raise SystemExit("invalid PE signature")
    num_sections = struct.unpack_from("<H", data, pe + 6)[0]
    opt_size = struct.unpack_from("<H", data, pe + 20)[0]
    opt = pe + 24
    magic = struct.unpack_from("<H", data, opt)[0]
    if magic != 0x20B:
        raise SystemExit("only PE32+ executables are supported")
    section_alignment = struct.unpack_from("<I", data, opt + 32)[0]
    file_alignment = struct.unpack_from("<I", data, opt + 36)[0]
    size_of_image = struct.unpack_from("<I", data, opt + 56)[0]
    size_of_headers = struct.unpack_from("<I", data, opt + 60)[0]
    section_table = opt + opt_size
    first_raw = min(
        struct.unpack_from("<I", data, section_table + i * 40 + 20)[0]
        for i in range(num_sections)
        if struct.unpack_from("<I", data, section_table + i * 40 + 16)[0] > 0
    )
    if section_table + (num_sections + 1) * 40 > min(first_raw, size_of_headers):
        raise SystemExit("no room for an additional PE section header")

    resources_rva, _resources_size = struct.unpack_from("<II", data, opt + 112 + 2 * 8)
    if resources_rva != 0:
        raise SystemExit("input executable already has a resource directory")

    new_rva = align(size_of_image, section_alignment)
    rsrc = build_rsrc(icon_bytes, version, new_rva)
    raw_ptr = align(len(data), file_alignment)
    while len(data) < raw_ptr:
        data.append(0)
    raw_size = align(len(rsrc), file_alignment)
    data.extend(rsrc)
    while len(data) < raw_ptr + raw_size:
        data.append(0)

    section_header = section_table + num_sections * 40
    data[section_header:section_header + 40] = b"\x00" * 40
    data[section_header:section_header + 8] = b".rsrc\x00\x00\x00"
    struct.pack_into("<IIII", data, section_header + 8, len(rsrc), new_rva, raw_size, raw_ptr)
    struct.pack_into("<I", data, section_header + 36, 0x40000040)  # initialized data | read

    struct.pack_into("<H", data, pe + 6, num_sections + 1)
    struct.pack_into("<I", data, opt + 56, new_rva + align(len(rsrc), section_alignment))
    struct.pack_into("<II", data, opt + 112 + 2 * 8, new_rva, len(rsrc))
    # Optional header CheckSum is zero in GNU-linked binaries; Windows accepts it.
    return bytes(data)


def main() -> int:
    version = read_version()
    exe = build_cargo()
    icon_bytes = (ASSETS / "UWD3.ico").read_bytes()
    pe_bytes = exe.read_bytes()
    output_bytes = inject_resources(pe_bytes, icon_bytes, version)
    DIST.mkdir(parents=True, exist_ok=True)
    output_name = f"UWD3-{version}-win-x64.exe"
    output = DIST / output_name
    output.write_bytes(output_bytes)
    digest = hashlib.sha256(output_bytes).hexdigest()
    (DIST / "SHA256SUMS.txt").write_text(f"{digest}  {output_name}\n", encoding="utf-8")
    print(f"[done] {output}")
    print(f"       size: {len(output_bytes):,} bytes ({len(output_bytes) / 1024:.1f} KiB)")
    print(f"       sha256: {digest}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
