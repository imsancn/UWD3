# Universal Watermark Disabler 3 (UWD3)

English | [简体中文](README.zh-CN.md)

<img src="Assets/UWD3Icon.png" alt="Universal Watermark Disabler 3 (UWD3) icon" width="420" />

Universal Watermark Disabler 3 (UWD3) is the third generation of the Universal Watermark Disabler series. It is a WinUI 3 utility for keeping the Windows Insider build watermark hidden while the current user's Explorer process is running. It resolves the watermark routine from the installed `shell32.dll` PDB and, when Microsoft has not published that symbol for the current build, validates a match from a nearby Insider PDB. It patches the live `explorer.exe` process and watches for Explorer restarts so it can apply the change again. It can also start silently in the notification area when you sign in.

## Effect and screenshots

![Before and after: the Insider Preview evaluation watermark is removed from the desktop](Assets/UWD3-Effect.png)

*Before / after: turning on **Remove desktop watermark** clears the bottom-right Insider Preview evaluation watermark live, without restarting Explorer.*

![UWD3 running on Windows 11 Insider build 29728](Assets/UWD3-Screenshot.png)

*UWD3 running on Windows 11 Insider Preview build 29728.*

Created by [@imsancn](https://github.com/imsancn) · Code by 大肥鱼 (DeepSeek)

UWD3 builds on the open-source WatermarkGuard codebase by XZDDev and continues the work of [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) by pr701 and [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) by @machineonamission. Full credits, references and the Windows modification disclaimer are listed at the end of this document.

## User setup

1. Download the latest UWD3 release from [GitHub Releases](https://github.com/imsancn/WatermarkGuard/releases/latest).
2. Run `UWD3.exe` (single-file build), or extract the portable zip and run `UWD3.exe` inside the extracted folder. Keep the executable name `UWD3.exe`: renaming it breaks WinUI resource lookup. The single-file build selects the x64 runtime; build from source for ARM64.
3. Launch UWD3. On first use, it needs internet access to retrieve the matching or nearby Microsoft PDB and, when needed, the reference `shell32.dll`; these are cached in `%LOCALAPPDATA%\UWD3\Symbols`.
4. Leave the app running in the notification area to monitor Explorer. Closing the window minimizes it there; choose **Exit** from the tray menu to stop it.
5. The home page exposes only the core controls. Keep **Remove desktop watermark** on to apply the change now and reapply it whenever Explorer restarts. Turn it off to restore the original watermark in the current Explorer process without restarting Explorer. **Start with Windows** is on by default on first run, so UWD3 launches silently in the tray at sign-in; turn it off from the switch if you prefer a manual start. Both settings apply only to your Windows account. On every launch the sign-in entry is re-synced to the running executable, so moving, renaming, or replacing `UWD3.exe` only requires running it once.
6. The footer holds the language selector (follow Windows, English, or Simplified Chinese) and the short credits line.
7. **Windows specifications** stays collapsed behind **Details**. Expand it to see the same values as Settings → System → About (edition, version, install date, evaluation end date, OS build, feature experience pack, and architecture).

Turning **Remove desktop watermark** off and on again retries the current Explorer process. A nearby-build match is accepted only when multiple code anchors identify one candidate and the candidate is a function entry with the same size as the PDB reference. Explorer or Windows updates can change the internal routine.

## How UWD3 resolves and disables the watermark

UWD3 shares the series' core idea: find `CDesktopWatermark::s_DesktopBuildPaint` in `shell32.dll` and replace the routine's first instruction with a return instruction in the running Explorer process. UWD2 obtains the PDB identity through DbgHelp, downloads that exact PDB, and reads its public function symbol. It caches the resulting RVA for later runs. See the [UWD2 overview](https://github.com/machineonamission/uwd2), [symbol parser](https://github.com/machineonamission/uwd2/blob/master/src/parse_pdb.rs), and [injector](https://github.com/machineonamission/uwd2/blob/master/src/inject.rs).

UWD3 adds several steps around that shared core:

- **Targets the desktop's Explorer process.** It asks Windows for the shell desktop window and patches the process that owns it. This avoids selecting an unrelated `explorer.exe` that may only be hosting a File Explorer window.
- **Reads the installed DLL's PDB identity directly.** It extracts the CodeView GUID and age from the installed `shell32.dll`, downloads that exact Microsoft PDB, and looks for the exact painter function. The RVA must also be a function entry in the installed image's runtime-function table before it can be used.
- **Falls back to a nearby Insider PDB.** If the exact PDB is unavailable or lacks the symbol, UWD3 selects an earlier same-architecture Insider `shell32.dll` from WinbIndex, downloads its DLL and PDB, and uses the PDB's painter function as a reference. UWD2 has no nearby-build fallback, so it can stop working when Microsoft's symbol server has not published the current PDB.
- **Relocates and validates the reference function.** This fallback samples 24-byte code anchors through the reference function and votes for their locations in the installed DLL. It accepts only a strong, unambiguous match, then checks that the address is a function entry and that the installed function size exactly matches the reference. UWD2 uses the RVA from the exact PDB and does not relocate a function body from another build.
- **Supports x64 and ARM64.** UWD3 uses the architecture's return instruction and interprets the corresponding runtime-function table format when validating function entries and sizes. UWD2's README documents x86-family support and excludes ARM devices.
- **Protects the live code write.** Before changing Explorer memory, UWD3 makes the target page writable, writes the return instruction, flushes the instruction cache, then restores the original page protection. UWD2 writes the return instruction with `WriteProcessMemory` directly.
- **Tracks Explorer restarts.** UWD3 watches for the desktop Explorer process to restart and applies the change again. It also restores the original routine bytes live when the in-app switch is turned off.
- **Built-in uninstaller.** UWD3 ships with its own validated uninstaller and per-user settings cleanup.

The exact PDB and nearby reference files are cached under `%LOCALAPPDATA%\UWD3\Symbols`. If neither symbol route produces a validated function, UWD3 reports the failure and leaves Explorer memory unchanged.

## Performance and resource use

- **No idle polling.** The monitor waits on the shell `explorer.exe` process handle (`WaitForExitAsync`) instead of calling `GetShellWindow` every two seconds; idle wakeups drop to a 15-second safety re-check with no allocations.
- **Resolved RVA is cached per installed `shell32.dll`.** Explorer restarts and switch toggles skip the 16 MB DLL read, PDB parsing, and network checks; the cache is keyed on the DLL's length and timestamp and refreshes automatically after a Windows update.
- **Hidden sign-in start does not create the WinUI window.** `--background` runs a native hidden window, the tray icon, and the monitor only; the WinUI visual tree is created only when you open the window from the tray, cutting resident memory for the common auto-start case.
- **Small icon decode.** The header image is decoded at 128 px instead of the full 1024 px source.
- **Separate offline cache.** Symbol files are reused from `%LOCALAPPDATA%\UWD3\Symbols`; no network access is needed once the current build has been resolved.

## Uninstall

UWD3 includes its own uninstaller. Right-click the tray icon and choose **Uninstall Universal Watermark Disabler 3…**, or run:

```powershell
UWD3.exe --uninstall
UWD3.exe --uninstall --silent --restart-explorer
```

The uninstaller stops other running instances from the same installation, removes the sign-in entry, per-user settings and cached symbols, and deletes only files owned by UWD3 after exit. If an older beta build saved an `svsvc` startup value, the uninstaller restores it when appropriate. For single-file builds only `UWD3.exe` (and its temporary extraction folder) is removed; unrelated files in the same folder are kept. Folder deployments include `UWD3.payload.txt`; if unknown files are present the uninstaller stops rather than deleting them. Installations whose folder is not writable must be uninstalled by running as administrator.

Interactive use restarts Explorer so the desktop watermark returns immediately; open File Explorer windows close. `--silent` skips the confirmation dialog, and in silent mode Explorer is restarted only when `--restart-explorer` is also passed (or have your installer restart Explorer/Restart Windows).

## Contributor setup

### Requirements

- Windows 10 version 2004 (build 19041) or later.
- Visual Studio 2022 with the **WinUI application development** workload, or the .NET 10 SDK and Windows App SDK / WinUI 3 tooling.
- x64 or ARM64 target architecture. x86 is not supported.

### Build and run

1. Clone or download this repository.
2. Open `UWD3.slnx` in Visual Studio, restore NuGet packages, and select the x64 or ARM64 target.
3. Build and run the `UWD3` project.

The project targets `net10.0-windows10.0.19041.0`. It uses WinUI 3 and a native notification-area icon without Windows Forms or WPF. The project file points the application icon to `Assets/UWD3.ico`; the PNG version is used in the app and this README.

## Behavior and limitations

- UWD3 is the successor to [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) by pr701 and [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) by @machineonamission. It relies on undocumented Windows internals, so compatibility depends on the Windows build.
- The Explorer watermark patch does not edit `shell32.dll` or activate Windows.
- The change is made to executable memory in the current user's `explorer.exe`. It does not install a service or request elevation. An incompatible Windows update could cause symbol resolution to fail or make Explorer unstable.
- **Start with Windows** is enabled by default on first run. It writes `UWD3` with `--background` to the current user's `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` key; turning the switch off removes the entry and remembers that choice in `HKCU\Software\XZDDev\UWD3`.
- Internet access is required when symbols need to be fetched or refreshed. Cached PDBs, reference images, and the validated watermark RVA (`resolution.json`) are kept under `%LOCALAPPDATA%\UWD3\Symbols`, so later sign-in starts need neither the network nor PDB parsing.
- At sign-in the notification area may not be ready yet: the tray icon retries and re-registers after the taskbar is recreated, and a tray failure never prevents the watermark monitor from starting.
- A diagnostic log is written to `%LOCALAPPDATA%\UWD3\logs\uwd3.log` (launch mode, watermark RVA resolution/cache, monitor status changes, and tray/sign-in issues) to help troubleshoot starts that do not take effect after sign-in.
- Current support intent is x64 and ARM64; x86 is not supported.
- Last tested on Windows 11 Pro Insider Preview build `29728.1002.rs_prerelease.261210-1517` (x64).

## Disclaimer

UWD3 is an independent, unofficial tool. It is **not affiliated with, sponsored by, or endorsed by Microsoft Corporation**. Microsoft, Windows, Windows Insider Preview and related marks are trademarks of Microsoft Corporation. You are responsible for complying with applicable Microsoft license terms and local laws.

- **It changes runtime behaviour of Windows Explorer.** UWD3 writes a return instruction into the in-memory copy of `shell32.dll` inside the current user's `explorer.exe` process. It does not edit `shell32.dll` on disk, Windows activation, licenses or system services, and it does not activate Windows or unlock paid features. Removing an evaluation watermark grants no licence rights.
- **Undocumented internals can change without notice.** The watermark routine is not a public Windows API. Windows updates, Insider builds, security software or organizational policies may change it; the patch may stop working, fail to resolve symbols, or cause Explorer instability. Use it at your own risk.
- **No warranty.** The software is provided "as is", without warranty of any kind, to the extent permitted by the GNU Affero General Public License v3.0.
- **Third-party data.** Symbol lookups use Microsoft's public symbol server and WinbIndex data by m417z; their availability and accuracy are not guaranteed.

## Credits and references

### UWD3 author and code

- **imsancn** — project author and maintainer, GitHub [@imsancn](https://github.com/imsancn)
- **大肥鱼 (DeepSeek)** — code and implementation assistance ("Code by 大肥鱼 (DeepSeek)")

### Open-source code reference

- **WatermarkGuard** by **XZDDev** — original open-source WatermarkGuard project (`github.com/XZDDev/WatermarkGuard`). UWD3 evolves that codebase: its WinUI 3 shell, Explorer watermark patcher, PDB resolution pipeline, tray integration and built-in uninstaller are derived from or adapted from XZDDev's open-source implementation, with the UWD3 branding, localization, live restore, resource-use optimizations and UI rework added on top. The original project is licensed under AGPL-3.0; its attribution and license terms are retained.

### Series and prior work

- **Universal Watermark Disabler (UWD)** by **pr701** — [github.com/pr701/universal-watermark-disabler](https://github.com/pr701/universal-watermark-disabler). The original first-generation tool and the source of the series' idea: locate `CDesktopWatermark::s_DesktopBuildPaint` in `shell32.dll` and disable the desktop watermark by replacing the routine's entry instruction in the running Explorer process.
- **Universal Watermark Disabler 2 (UWD2)** by **machineonamission** (@machineonamission) — [github.com/machineonamission/uwd2](https://github.com/machineonamission/uwd2). Reference for the second-generation approach: reading the CodeView PDB identity through DbgHelp, parsing the public function symbol from the downloaded PDB, and patching the running Explorer process. Specific files referenced while documenting the shared approach: [README overview](https://github.com/machineonamission/uwd2), [symbol parser `src/parse_pdb.rs`](https://github.com/machineonamission/uwd2/blob/master/src/parse_pdb.rs), and [injector `src/inject.rs`](https://github.com/machineonamission/uwd2/blob/master/src/inject.rs). UWD2 is licensed under AGPL-3.0.
- UWD3 is an independent third-generation implementation in C# / .NET and WinUI 3. It does not include source files from UWD or UWD2; the dark-ink roundel and orange badge icon are UWD3 artwork that continues the series' visual identity.

### Symbols and external data

- **Microsoft Symbol Server** — `https://msdl.microsoft.com/download/symbols/`. Used to download Microsoft public PDBs and reference `shell32.dll` images for symbol resolution. Microsoft, Windows, and related marks are trademarks of Microsoft Corporation; UWD3 is not affiliated with or endorsed by Microsoft.
- **WinbIndex** by **m417z** — [winbindex.m417z.com](https://winbindex.m417z.com) · [github.com/m417z/winbindex](https://github.com/m417z/winbindex). Used to locate nearby same-architecture Insider `shell32.dll` builds when the exact PDB has not published the watermark symbol yet.

### Runtime and UI components

- **.NET 10** runtime and self-contained publishing — MIT license, .NET Foundation / Microsoft.
- **Windows App SDK / WinUI 3** — MIT license, Microsoft.
- **Windows SDK / DbgHelp** — PDB symbol enumeration and Windows API interop, Microsoft.
- Segoe UI, Microsoft YaHei and Consolas system fonts are used for UI text rendering; no third-party font files are bundled.

If a credit is missing or inaccurate, please open an issue and it will be corrected.

## Licensing and attribution

This project is licensed under the GNU Affero General Public License v3.0; see [`LICENSE`](LICENSE). UWD3 is the third generation of the Universal Watermark Disabler series and builds on [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) by pr701 and [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) by @machineonamission. UWD2 is also licensed under AGPL-3.0. Keep the upstream attribution and applicable license terms with derivative distributions, and include the corresponding source when distributing a release.
