using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace UWD3;

/// <summary>Resolution persisted across sign-in starts so a reboot does not need PDB parsing or network access.</summary>
internal sealed record SavedResolution(string ImagePath, long Length, long LastWriteUtcTicks, uint Timestamp,
    uint ImageSize, ulong Rva, uint FunctionSize, string Resolution);

/// <summary>Resolves the watermark routine from the installed shell32 PDB and patches only the live Explorer process.</summary>
internal static class WatermarkPatcher
{
    private static readonly object SymbolLock = new();
    // RVA resolution is tied to the installed shell32.dll. Caching the validated
    // result avoids re-reading the 16 MB DLL and parsing the cached PDB on every
    // Explorer restart or switch toggle; any Windows update changes the stamp.
    private static (string ImagePath, long Length, DateTime LastWriteUtc, ulong Rva, string Resolution)? _cachedResolution;

    private static string SavedResolutionPath => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "UWD3", "Symbols", "resolution.json");

    public static StatusReport Apply(int processId)
    {
        if (RuntimeInformation.ProcessArchitecture is not (Architecture.X64 or Architecture.Arm64))
            return StatusReport.UnsupportedArchitecture(RuntimeInformation.ProcessArchitecture.ToString());

        using var target = Process.GetProcessById(processId);
        if (target.HasExited) return StatusReport.ExplorerExited;
        var shell32 = target.Modules.Cast<ProcessModule>()
            .FirstOrDefault(m => string.Equals(m.ModuleName, "shell32.dll", StringComparison.OrdinalIgnoreCase));
        if (shell32 is null) return StatusReport.Shell32Missing;

        var (rva, resolution) = ResolveWatermarkRva();
        var address = new IntPtr(checked(shell32.BaseAddress.ToInt64() + (long)rva));
        var patch = CreatePatchBytes();

        var handle = Native.OpenProcess(Native.PROCESS_QUERY_INFORMATION | Native.PROCESS_VM_OPERATION |
                                        Native.PROCESS_VM_READ | Native.PROCESS_VM_WRITE, false, processId);
        if (handle == IntPtr.Zero) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherOpenExplorerFailed"));
        try
        {
            var original = new byte[patch.Length];
            if (!Native.ReadProcessMemory(handle, address, original, (nuint)original.Length, out var read) || read != (nuint)original.Length)
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherReadRoutineFailed"));
            if (original.SequenceEqual(patch))
            {
                var refreshed = Native.RefreshDesktop();
                var refreshStatus = Loc.T(refreshed ? "RefreshRequestedClause" : "RefreshUnavailableClause");
                return StatusReport.AlreadyDisabled(processId,
                    Loc.F("PatcherAlreadyDisabled", rva, processId, resolution, refreshStatus));
            }
            if (original.All(b => b == 0x00 || b == 0xCC)) return StatusReport.UnexpectedCodeRegion;

            if (!Native.VirtualProtectEx(handle, address, (nuint)patch.Length, Native.PAGE_EXECUTE_READWRITE, out var oldProtect))
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherProtectFailed"));
            try
            {
                if (!Native.WriteProcessMemory(handle, address, patch, (nuint)patch.Length, out var written) || written != (nuint)patch.Length)
                    throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherWriteFailed"));
                Native.FlushInstructionCache(handle, address, (nuint)patch.Length);
            }
            finally { Native.VirtualProtectEx(handle, address, (nuint)patch.Length, oldProtect, out _); }
            var desktopRefreshed = Native.RefreshDesktop();
            var desktopStatus = Loc.T(desktopRefreshed ? "RefreshRequestedSentence" : "RefreshUnavailableSentence");
            return StatusReport.Applied(processId, Loc.F("PatcherApplied", processId, resolution, desktopStatus));
        }
        finally { Native.CloseHandle(handle); }
    }

    public static StatusReport Restore(int processId)
    {
        if (RuntimeInformation.ProcessArchitecture is not (Architecture.X64 or Architecture.Arm64))
            return StatusReport.UnsupportedArchitecture(RuntimeInformation.ProcessArchitecture.ToString());

        using var target = Process.GetProcessById(processId);
        if (target.HasExited) return StatusReport.ExplorerExited;
        var shell32 = target.Modules.Cast<ProcessModule>()
            .FirstOrDefault(m => string.Equals(m.ModuleName, "shell32.dll", StringComparison.OrdinalIgnoreCase));
        if (shell32 is null) return StatusReport.Shell32Missing;

        var (rva, resolution) = ResolveWatermarkRva();
        var patch = CreatePatchBytes();
        var imagePath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "System32", "shell32.dll");
        var image = File.ReadAllBytes(imagePath);
        var fileOffset = RvaToFileOffset(image, rva, patch.Length);
        var original = image.AsSpan(fileOffset, patch.Length).ToArray();
        var address = new IntPtr(checked(shell32.BaseAddress.ToInt64() + (long)rva));

        var handle = Native.OpenProcess(Native.PROCESS_QUERY_INFORMATION | Native.PROCESS_VM_OPERATION |
                                        Native.PROCESS_VM_READ | Native.PROCESS_VM_WRITE, false, processId);
        if (handle == IntPtr.Zero) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherOpenExplorerFailed"));
        try
        {
            var current = new byte[patch.Length];
            if (!Native.ReadProcessMemory(handle, address, current, (nuint)current.Length, out var read) || read != (nuint)current.Length)
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherReadRoutineFailed"));
            if (current.SequenceEqual(original))
            {
                var refreshed = Native.RefreshDesktop();
                var refreshStatus = Loc.T(refreshed ? "RefreshRequestedClause" : "RefreshUnavailableClause");
                return StatusReport.AlreadyRestored(processId,
                    Loc.F("PatcherAlreadyRestored", rva, processId, resolution, refreshStatus));
            }
            if (!current.SequenceEqual(patch))
                return StatusReport.RestoreFailed(Loc.F("PatcherRestoreUnexpected", processId));

            if (!Native.VirtualProtectEx(handle, address, (nuint)original.Length, Native.PAGE_EXECUTE_READWRITE, out var oldProtect))
                throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherProtectFailed"));
            try
            {
                if (!Native.WriteProcessMemory(handle, address, original, (nuint)original.Length, out var written) || written != (nuint)original.Length)
                    throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("PatcherWriteFailed"));
                Native.FlushInstructionCache(handle, address, (nuint)original.Length);
            }
            finally { Native.VirtualProtectEx(handle, address, (nuint)original.Length, oldProtect, out _); }

            var desktopRefreshed = Native.RefreshDesktop();
            var desktopStatus = Loc.T(desktopRefreshed ? "RefreshRequestedSentence" : "RefreshUnavailableSentence");
            return StatusReport.Restored(processId, Loc.F("PatcherRestored", processId, resolution, desktopStatus));
        }
        finally { Native.CloseHandle(handle); }
    }

    private static byte[] CreatePatchBytes() =>
        RuntimeInformation.ProcessArchitecture == Architecture.Arm64
            ? new byte[] { 0xC0, 0x03, 0x5F, 0xD6 } // ARM64 RET
            : new byte[] { 0xC3 };                 // x64 RET

    private static int RvaToFileOffset(byte[] image, ulong rva, int length)
    {
        if (image.Length < 0x40 || image[0] != (byte)'M' || image[1] != (byte)'Z')
            throw new InvalidDataException(Loc.T("ResolverInvalidPeFile"));
        var pe = BitConverter.ToInt32(image, 0x3c);
        if (pe < 0 || pe > image.Length - 24 || BitConverter.ToUInt32(image, pe) != 0x00004550)
            throw new InvalidDataException(Loc.T("ResolverInvalidPeHeader"));
        var sectionCount = BitConverter.ToUInt16(image, pe + 6);
        var optionalSize = BitConverter.ToUInt16(image, pe + 20);
        var sectionTable = pe + 24 + optionalSize;
        for (var i = 0; i < sectionCount; i++)
        {
            var section = sectionTable + i * 40;
            if (section < 0 || section > image.Length - 40) break;
            var virtualSize = BitConverter.ToUInt32(image, section + 8);
            var virtualAddress = BitConverter.ToUInt32(image, section + 12);
            var rawSize = BitConverter.ToUInt32(image, section + 16);
            var rawPointer = BitConverter.ToUInt32(image, section + 20);
            var span = Math.Max(virtualSize, rawSize);
            if (rva < virtualAddress || rva - virtualAddress >= span) continue;
            var delta = rva - virtualAddress;
            if (delta >= rawSize) throw new InvalidDataException(Loc.T("PatcherRestoreRvaOutOfRange"));
            var offset = rawPointer + delta;
            if (offset > int.MaxValue || (long)offset + length > image.Length)
                throw new InvalidDataException(Loc.T("PatcherRestoreRvaOutOfRange"));
            return (int)offset;
        }
        throw new InvalidDataException(Loc.T("PatcherRestoreRvaOutOfRange"));
    }

    private static (ulong Rva, string Method) ResolveWatermarkRva()
    {
        lock (SymbolLock)
        {
            var image = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "System32", "shell32.dll");
            var info = new FileInfo(image);
            if (_cachedResolution is { } cached && cached.ImagePath == image &&
                cached.Length == info.Length && cached.LastWriteUtc == info.LastWriteTimeUtc)
            {
                return (cached.Rva, cached.Resolution);
            }

            // Resolve directly from shell32.dll's CodeView GUID+age PDB first,
            // following UWD2. The neighboring-build match is the only fallback.
            var architecture = RuntimeInformation.ProcessArchitecture;
            var bytes = File.ReadAllBytes(image);
            var hasIdentity = WatermarkNeighborResolver.TryReadIdentity(bytes, architecture, out var timestamp, out var imageSize);

            // A previous run already validated this RVA for this exact image. Reuse it
            // on later sign-in starts so boot-time runs do not depend on the network,
            // the WinbIndex index, or DbgHelp parsing the cached PDB again.
            if (hasIdentity && LoadSavedResolution() is { } saved &&
                string.Equals(saved.ImagePath, image, StringComparison.OrdinalIgnoreCase) &&
                saved.Length == info.Length && saved.LastWriteUtcTicks == info.LastWriteTimeUtc.Ticks &&
                saved.Timestamp == timestamp && saved.ImageSize == imageSize &&
                WatermarkNeighborResolver.ValidateResolvedRva(bytes, architecture, saved.Rva, saved.FunctionSize))
            {
                DiagnosticsLog.Write($"Using saved watermark resolution 0x{saved.Rva:X} ({saved.Resolution}).");
                _cachedResolution = (image, info.Length, info.LastWriteTimeUtc, saved.Rva, saved.Resolution);
                return (saved.Rva, saved.Resolution);
            }

            var resolved = WatermarkNeighborResolver.TryResolve(image, bytes, architecture, out var diagnostic);
            if (resolved is { } match)
            {
                DiagnosticsLog.Write($"Resolved watermark RVA 0x{match.Rva:X} ({match.Resolution}).");
                SaveResolution(new SavedResolution(image, info.Length, info.LastWriteTimeUtc.Ticks,
                    hasIdentity ? timestamp : 0, hasIdentity ? imageSize : 0, match.Rva, match.FunctionSize, match.Resolution));
                _cachedResolution = (image, info.Length, info.LastWriteTimeUtc, match.Rva, match.Resolution);
                return (match.Rva, match.Resolution);
            }
            DiagnosticsLog.Write($"Watermark resolution failed: {diagnostic}");
            throw new InvalidOperationException(Loc.F("PatcherNoChangeMade", diagnostic));
        }
    }

    private static SavedResolution? LoadSavedResolution()
    {
        try
        {
            var path = SavedResolutionPath;
            if (!File.Exists(path)) return null;
            return JsonSerializer.Deserialize<SavedResolution>(File.ReadAllText(path));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException or NotSupportedException)
        {
            return null;
        }
    }

    private static void SaveResolution(SavedResolution resolution)
    {
        try
        {
            var path = SavedResolutionPath;
            var folder = Path.GetDirectoryName(path);
            if (folder is not null) Directory.CreateDirectory(folder);
            var temp = path + ".tmp";
            File.WriteAllText(temp, JsonSerializer.Serialize(resolution));
            File.Move(temp, path, true);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or NotSupportedException)
        {
            DiagnosticsLog.Write($"Saving resolution cache failed: {ex.GetType().Name}: {ex.Message}");
        }
    }

    private static class Native
    {
        internal const uint PROCESS_VM_OPERATION = 0x0008;
        internal const uint PROCESS_VM_READ = 0x0010;
        internal const uint PROCESS_VM_WRITE = 0x0020;
        internal const uint PROCESS_QUERY_INFORMATION = 0x0400;
        internal const uint PAGE_EXECUTE_READWRITE = 0x40;
        private const uint SHCNE_ASSOCCHANGED = 0x08000000;
        private const uint SHCNF_IDLIST = 0x0000;
        private const uint WM_COMMAND = 0x0111;
        private const uint RDW_INVALIDATE = 0x0001;
        private const uint RDW_ERASE = 0x0004;
        private const uint RDW_ALLCHILDREN = 0x0080;
        private const int ShowDesktopIconsCommand = 0x7402;
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern IntPtr FindWindowW(string className, string? windowName);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string? className, string? windowName);
        [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern IntPtr SendMessageW(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);
        [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool RedrawWindow(IntPtr hwnd, IntPtr updateRect, IntPtr updateRegion, uint flags);
        [DllImport("shell32.dll")] private static extern void SHChangeNotify(uint eventId, uint flags, IntPtr item1, IntPtr item2);

        internal static bool RefreshDesktop()
        {
            var programManager = FindWindowW("Progman", "Program Manager");
            var defView = FindDesktopDefView(programManager);
            if (programManager == IntPtr.Zero && defView == IntPtr.Zero) return false;

            // UWD2 uses this shell notification to trigger a desktop repaint.
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, IntPtr.Zero, IntPtr.Zero);

            // Newer shells do not always keep SHELLDLL_DefView as Progman's first child
            // (it can sit under a top-level WorkerW). Invalidate the host desktop window
            // as well so an already painted watermark is repainted without it.
            var host = programManager != IntPtr.Zero ? programManager : GetParent(defView);
            if (host != IntPtr.Zero)
                _ = RedrawWindow(host, IntPtr.Zero, IntPtr.Zero, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);

            var desktopIcons = defView != IntPtr.Zero ? FindWindowExW(defView, IntPtr.Zero, "SysListView32", null) : IntPtr.Zero;
            if (desktopIcons != IntPtr.Zero && !IsWindowVisible(desktopIcons))
            {
                // With desktop icons hidden, the notification does not repaint
                // the watermark; toggle the desktop icons off and back on.
                var command = new IntPtr(ShowDesktopIconsCommand);
                var target = host != IntPtr.Zero ? host : programManager;
                _ = SendMessageW(target, WM_COMMAND, command, IntPtr.Zero);
                _ = SendMessageW(target, WM_COMMAND, command, IntPtr.Zero);
            }
            return true;
        }

        private static IntPtr FindDesktopDefView(IntPtr programManager)
        {
            if (programManager != IntPtr.Zero)
            {
                var direct = FindWindowExW(programManager, IntPtr.Zero, "SHELLDLL_DefView", null);
                if (direct != IntPtr.Zero) return direct;
                var child = IntPtr.Zero;
                while ((child = FindWindowExW(programManager, child, null, null)) != IntPtr.Zero)
                {
                    var nested = FindWindowExW(child, IntPtr.Zero, "SHELLDLL_DefView", null);
                    if (nested != IntPtr.Zero) return nested;
                }
            }

            // With a wallpaper slideshow or newer shells, SHELLDLL_DefView lives under a WorkerW.
            var worker = IntPtr.Zero;
            while ((worker = FindWindowExW(IntPtr.Zero, worker, "WorkerW", null)) != IntPtr.Zero)
            {
                var view = FindWindowExW(worker, IntPtr.Zero, "SHELLDLL_DefView", null);
                if (view != IntPtr.Zero) return view;
            }
            return IntPtr.Zero;
        }

        [DllImport("user32.dll")] private static extern IntPtr GetParent(IntPtr hwnd);
        [DllImport("kernel32.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] internal static extern bool CloseHandle(IntPtr handle);
        [DllImport("kernel32.dll", SetLastError = true)] internal static extern IntPtr OpenProcess(uint access, [MarshalAs(UnmanagedType.Bool)] bool inherit, int processId);
        [DllImport("kernel32.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] internal static extern bool ReadProcessMemory(IntPtr process, IntPtr address, [Out] byte[] buffer, nuint size, out nuint read);
        [DllImport("kernel32.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] internal static extern bool WriteProcessMemory(IntPtr process, IntPtr address, byte[] buffer, nuint size, out nuint written);
        [DllImport("kernel32.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] internal static extern bool VirtualProtectEx(IntPtr process, IntPtr address, nuint size, uint newProtect, out uint oldProtect);
        [DllImport("kernel32.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] internal static extern bool FlushInstructionCache(IntPtr process, IntPtr address, nuint size);

    }
}
