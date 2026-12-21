# Universal Watermark Disabler 3 (UWD3) 2.1.0

[简体中文](README.md) | English

<img src="Assets/UWD3Icon.png" alt="Universal Watermark Disabler 3 (UWD3) icon" width="420" />

Universal Watermark Disabler 3 (UWD3) hides the Windows Insider Preview desktop watermark while the current user's Explorer process is running. **Version 2.1.0** is a **Rust + native Win32** rewrite: a single portable exe of about 666 KiB with no installer and no runtime dependencies (no .NET, WinUI or WebView), using about 3.5 MB of private memory.

- Technical documentation: [`rust/README.md`](rust/README.md)
- Changelog: [`rust/CHANGELOG.md`](rust/CHANGELOG.md)

## Screenshots

![Before / after: the Insider Preview evaluation watermark is removed from the desktop](Assets/UWD3-Effect.png)

*Turning on **Remove desktop watermark** clears the bottom-right Insider Preview evaluation watermark live, without restarting Explorer.*

![UWD3 2.1.0 main window on Windows 11 Insider build 29728](Assets/UWD3-Screenshot.png)

*UWD3 2.1.0 main window: watermark removed, sign-in startup and Windows specifications (Windows 11 Pro Insider Preview 29728.1002).*

## Download and run

- **Portable build:** `UWD3-2.1.0-win-x64.exe` (682,496 bytes / 666.5 KiB)
- **SHA-256:** `4b80add89d2867a2ca7dc9f784d6c915d5b0d4d55af02fa11a170490c2b52dd0`
- No installation and no runtime required; rename or move the exe freely. Only Windows system DLLs are used.
- Double-click to open the window. The first symbol resolution needs internet access; afterwards it runs offline from the `%LOCALAPPDATA%\UWD3` cache.
- Closing the window hides it to the notification area (tray); use the tray menu to open it again or exit.
- **Start with Windows** is enabled by default on first run through the Task Scheduler logon task `\UWD3` (silent background start); it can be turned off in the window.

> The legacy 1.x C# / WinUI 3 sources remain at the repository root. The 2.1.0 native implementation lives in [`rust/`](rust/README.md) (development branch `rust-2.0`).

## Highlights in 2.1.0

- **Earlier sign-in startup:** a Task Scheduler logon task `\UWD3` (no trigger delay, `InteractiveToken` + `LeastPrivilege`, priority 3) starts the app earlier at sign-in without administrator rights. A legacy `Run\UWD3` value is migrated automatically, with a fallback to the `Run` key if Task Scheduler is unavailable.
- **Single-instance takeover:** before starting, a new instance ends any running UWD instance (clean exit first, then forced termination after 1.5 s) so duplicate tray icons and monitors do not accumulate.
- **Watermark resolution and patching:**
  - Reads the CodeView (RSDS) GUID + age from the installed `shell32.dll`, downloads the exact Microsoft PDB, and enumerates `CDesktopWatermark::s_DesktopBuildPaint` via DbgHelp.
  - When the exact PDB is unavailable, selects a nearby Insider build from WinbIndex, votes on 24-byte code anchors, and validates the function entry and size.
  - Patches the routine in the running `explorer.exe` (replaces its first instruction with a return), supports live restore of the original bytes, and reapplies the patch after Explorer restarts.
  - Caches the resolved RVA in `resolution.json`, sharing `%LOCALAPPDATA%\UWD3` with 1.x.
- **Native Win32 UI and tray:** GDI double-buffered drawing with high-DPI support; English / Simplified Chinese UI (follow system, English, or Simplified Chinese); expandable Windows specifications; clickable credits in the footer; embedded `UWD3.ico` for the window and taskbar.
- **Startup and loading optimizations:** cache validation reads only the `shell32.dll` PE header + exception directory (~285 KB instead of ~7.9 MB); restore reads only the target bytes; `--background` defers UI resources; Shell detection runs every 50 ms for the first 20 seconds after sign-in with fast retries.

### Performance (local Release measurements)

| Metric | 2.1.0 |
| --- | ---: |
| Portable single file | 666.5 KiB |
| Private memory, window visible | ~3.5 MB |
| Private memory, `--background` | ~3.0 MB |
| Threads | 2 |
| Background start → watermark ready (warm cache) | ~30 ms |

## Build from source

Requirements: Windows 10 build 20041 or later, x64 or ARM64 (x86 is not supported), Rust stable.

```powershell
cd rust
cargo test -p uwd-core
cargo build --release
python scripts/package-portable.py
```

Outputs: `rust/target/release/uwd.exe`, `uwd-cli.exe`, and the portable build at `rust/dist/UWD3-2.1.0-win-x64.exe` (with icon and version resources). See [`rust/README.md`](rust/README.md) for the full tech stack and crate list.

### Command-line tool

```powershell
uwd-cli resolve       # resolve the watermark RVA from shell32.dll (no process changes)
uwd-cli apply/restore # apply / restore the watermark patch in the current Explorer
uwd-cli specs         # print Windows specifications
uwd-cli status        # show version, Explorer PID, startup state, etc.
uwd-cli startup-on / startup-off   # enable / disable sign-in startup
uwd-cli task-xml / task-register <exe> / task-delete / task-exists   # logon task diagnostics
uwd-cli net <url>     # WinHTTP download diagnostics
```

## Compatibility and limitations

- Patches only the current user's `explorer.exe` process memory; it does not modify `shell32.dll` on disk and does not activate Windows or bypass licensing.
- The watermark routine is an undocumented Windows internal. Windows or Insider updates may break symbol resolution or require refreshing symbols. No service is installed and no elevation is requested.
- The built-in uninstaller, svsvc and other extras from 1.x are not yet migrated in 2.1.0; see [`rust/README.md`](rust/README.md) for details.
- Last tested on Windows 11 Pro Insider Preview `29728.1002` (x64).

## Disclaimer

UWD3 is an independent, unofficial tool and is **not affiliated with, sponsored or endorsed by Microsoft Corporation**. Microsoft, Windows, Windows Insider Preview and related marks are trademarks of Microsoft Corporation. The app modifies the runtime memory of the current user's Explorer process; undocumented internals can change with Windows updates, and the software is provided "as is" without warranties of any kind. Use at your own risk and comply with applicable Microsoft license terms and local laws. Removing the evaluation watermark grants no licensing rights.

## Credits and license

- **Author and maintainer:** [imsancn](https://github.com/imsancn); code by 大肥鱼 (DeepSeek)
- **Open-source foundation:** [WatermarkGuard](https://github.com/XZDDev/WatermarkGuard) by XZDDev
- **Prior work in the series:** [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) by pr701; [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) by @machineonamission
- **Symbols and external data:** Microsoft Symbol Server; [WinbIndex](https://winbindex.m417z.com) by m417z
- **2.1.0 runtime components:** Rust standard library; `windows-sys` 0.59 and `windows` 0.58 (Task Scheduler COM); `serde` / `serde_json`; `flate2`; Windows system components WinHTTP / DbgHelp / GDI
- Licensed under the [GNU Affero General Public License v3.0](LICENSE). Keep upstream attribution and applicable license terms when distributing derivatives.
