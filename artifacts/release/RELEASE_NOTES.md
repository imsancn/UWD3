# Universal Watermark Disabler 3 (UWD3) 1.2.0

English | [简体中文](RELEASE_NOTES.zh-CN.md)

Released: 2026-12-17 · win-x64 · self-contained (.NET 10 + Windows App SDK 2.7.2)

## Files

| File | Size | SHA-256 |
| --- | ---: | --- |
| `UWD3.exe` | 96,875,051 bytes (92.4 MiB) | `2afd9c86d7f2f7afc07e9c8203733f48bfbfd6e5b8dc139d686e9cc5853ae430` |
| `UWD3-1.2.0-win-x64-portable.zip` | 95,012,650 bytes (90.6 MiB) | `3eb6140db0d13d42c4501d48604b281ead788caadac4ecf56a5c1a5e4dd32767` |

- **Single-file `UWD3.exe`**: run directly. It extracts the runtime on first launch, so cold start is slower (~20 s). Keep the filename `UWD3.exe`; renaming breaks WinUI PRI resource lookup.
- **Portable zip**: extract the `UWD3-1.2.0-win-x64` folder and run `UWD3.exe` inside. 522 files, including `UWD3.payload.txt` (521 entries) used by the uninstaller. Warm start is about 1–2 seconds and memory use is lower.

## Highlights

- **Rebranded to Universal Watermark Disabler 3 (UWD3)** with a new ink-and-orange icon whose badge matches the UI accent.
- **Redesigned core home page**: one main "Remove desktop watermark" switch, "Start with Windows" row, collapsible Windows specifications, and a slim footer. Removed the Insider/Activation settings buttons, Beta svsvc panel, Preview caveat InfoBar, six-row specs card, start-minimized switch and link clutter.
- **Turn the switch off to restore the watermark immediately** in the running Explorer process without restarting Explorer; turn it on to reapply and keep watching for Explorer restarts.
- **Start with Windows is enabled by default on first run** and launches silently to the tray with `--background`; turning it off records the opt-out.
- **Performance and resource use**:
  - Explorer monitoring waits on the shell process handle instead of polling every 2 seconds (15 s safety re-check).
  - Validated watermark RVA is cached per installed `shell32.dll` (length + timestamp), skipping repeated DLL reads and PDB parsing on restarts and toggles.
  - Hidden sign-in start uses a native tray host and monitor without creating the WinUI window (~36% lower working set, 14 vs 30 threads in Debug measurements); the window is created lazily when opened from the tray.
  - Header icon decodes at 128 px instead of the full 1024 px image.
- **Built-in uninstaller retained**: removes only UWD3-owned files, validates the payload manifest, rejects unknown files/reparse points, stops same-install instances, removes per-user settings/cache/Run entry, restores a legacy saved svsvc value when applicable, and restarts Explorer interactively.

## Credits and disclaimer

- **Author**: @imsancn
- **Code by**: 大肥鱼 (DeepSeek)
- **Open-source code reference**: XZDDev's open-source WatermarkGuard codebase
- **Series inspiration**: UWD by pr701 · UWD2 by @machineonamission
- **Symbol data**: Microsoft Symbol Server · WinbIndex by m417z

UWD3 is an unofficial tool, not affiliated with or endorsed by Microsoft. It modifies Explorer process memory to remove the Insider Preview evaluation watermark without changing Windows activation. It relies on undocumented internals; Windows updates may break it or affect stability. Use at your own risk. Licensed under AGPL-3.0; include upstream attribution and source with derivative distributions.

## QA performed on this build

- Windows 11 Pro Insider Preview 29728.1002 (x64), 175% DPI.
- Portable zip extracted, launched, applied the change in <2 s with a warm symbol cache (cold online symbol fetch ~88 s on this network), UI status changed to "Removed", all six Windows specification values matched Settings.
- Single-file `UWD3.exe` cold start opened the main window in ~21 s (v1.2.0, 812×889 physical), full header/subtitle visible.
- Main switch off/on verified live restore without restarting Explorer; auto-start created `"...UWD3.exe" --background` with `StartWithWindows=1`.
- Debug and Release builds: 0 warnings, 0 errors.
