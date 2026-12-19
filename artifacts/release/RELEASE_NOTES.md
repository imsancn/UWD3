# Universal Watermark Disabler 3 (UWD3) 1.3.0

English | [简体中文](RELEASE_NOTES.zh-CN.md)

Released: 2026-12-19 · win-x64 · self-contained (.NET 10 + Windows App SDK 2.7.2)

## Files

| File | Size | SHA-256 |
| --- | ---: | --- |
| `UWD3.exe` | 70,790,415 bytes (67.5 MiB) | `5a43172a6e4caf3e8825310e1a6efdd375787c7c1538c24705fe2fbbc837566d` |
| `UWD3-1.3.0-win-x64-portable.zip` | 68,744,477 bytes (65.6 MiB) | `b53a4549addcbbc5da1f510e61a00acb0075ce157b289f6d14595ee0e53d78f0` |

- **Single-file `UWD3.exe`**: run directly. The bundle is compressed to stay under GitHub's 100 MB file limit; it extracts the runtime on first launch, so cold start is slower (~20 s). Keep the filename `UWD3.exe`; renaming breaks WinUI PRI resource lookup.
- **Portable zip**: extract the `UWD3-1.3.0-win-x64` folder and run `UWD3.exe` inside. 453 files, including `UWD3.payload.txt` (452 entries) used by the uninstaller. Warm start is about 1–2 seconds and memory use is lower.

## Highlights

- **Persistent watermark resolution cache.** The validated watermark RVA is saved to `resolution.json` under `%LOCALAPPDATA%\UWD3\Symbols`, bound to the exact installed `shell32.dll` (path, length, timestamp, PE identity) and re-validated before reuse. Later sign-in starts need neither network access nor PDB parsing.
- **Diagnostic log.** `%LOCALAPPDATA%\UWD3\logs\uwd3.log` records launch mode, RVA resolution/cache hits, monitor status changes, and sign-in/tray issues, so starts that do not take effect can be troubleshot without a debugger. Append-only, capped at 256 KB with one rotation.
- **Sign-in startup stays in sync.** With startup enabled, the Run command is re-synced to the currently running executable path on every launch; moving, renaming or replacing `UWD3.exe` no longer leaves a stale sign-in command.
- **More robust sign-in start.** The Explorer monitor now starts before the tray icon; the tray host retries when the taskbar is still initializing and a tray failure no longer prevents watermark monitoring. WinbIndex/network failures are handled as normal diagnostics that the monitor can retry.
- **Improved desktop repaint.** Finds `SHELLDLL_DefView` under `Progman` or a top-level `WorkerW` and redraws the desktop host, so an already-painted watermark is refreshed on newer shells and wallpaper slideshows.
- **Redesigned core home page**: one main "Remove desktop watermark" switch, "Start with Windows" row, collapsible Windows specifications, and a slim footer.
- **Turn the switch off to restore the watermark immediately** in the running Explorer process without restarting Explorer; turn it on to reapply and keep watching for Explorer restarts.
- **Performance and resource use**: Explorer monitoring waits on the shell process handle instead of polling (15 s safety re-check); the hidden sign-in start uses a native tray host and monitor without creating the WinUI window; the header icon decodes at 128 px.
- **Built-in uninstaller retained**: removes only UWD3-owned files, validates the payload manifest, rejects unknown files/reparse points, stops same-install instances, removes per-user settings/cache/Run entry, restores a legacy saved svsvc value when applicable, and restarts Explorer interactively.

## Credits and disclaimer

- **Author**: @imsancn
- **Code by**: 大肥鱼 (DeepSeek)
- **Open-source code reference**: XZDDev's open-source WatermarkGuard codebase
- **Series inspiration**: UWD by pr701 · UWD2 by @machineonamission
- **Symbol data**: Microsoft Symbol Server · WinbIndex by m417z

UWD3 is an unofficial tool, not affiliated with or endorsed by Microsoft. It modifies Explorer process memory to remove the Insider Preview evaluation watermark without changing Windows activation. It relies on undocumented internals; Windows updates may break it or affect stability. Use at your own risk. Licensed under AGPL-3.0; include upstream attribution and source with derivative distributions.

## QA performed on this build

- Release build: 0 warnings, 0 errors.
- Windows 11 Pro Insider Preview 29728.1002 (x64), 175% DPI.
- Single-file `UWD3.exe` launched as a window, reported version 1.3.0.0, entered `Watching`, reused the saved resolution `0x7AD20`, and reported `AlreadyDisabled` with a desktop refresh request.
- Diagnostic log confirmed launch mode, saved-resolution hit, monitor status changes, and sign-in command sync.
- Both release files pass SHA-256 verification; portable zip passes integrity check.
