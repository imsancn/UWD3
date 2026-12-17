using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32;

namespace WatermarkGuard;

/// <summary>
/// Built-in uninstaller: validates the installation layout, restores the svsvc setting,
/// removes startup/settings/cache, schedules deletion of app-owned files after exit,
/// and optionally restarts Explorer so the desktop watermark returns immediately.
/// </summary>
internal static class Uninstaller
{
    private const string PayloadManifestName = "WatermarkGuard.payload.txt";
    private const int IdYes = 6;
    private const uint MbYesNo = 0x00000004;
    private const uint MbIconWarning = 0x00000030;
    private const uint MbIconError = 0x00000010;
    private const uint MbSetForeground = 0x00010000;
    private const uint MbDefaultButton2 = 0x00000100;

    public static bool IsUninstallRequest() => HasArgument("--uninstall");

    public static bool IsSilentRequest() => HasArgument("--silent");

    public static bool IsRestartExplorerRequest() => HasArgument("--restart-explorer");

    public static bool Confirm(IntPtr ownerWindow) =>
        MessageBoxW(ownerWindow, Loc.T("UninstallConfirmMessage"), Loc.T("UninstallConfirmTitle"),
            MbYesNo | MbIconWarning | MbSetForeground | MbDefaultButton2) == IdYes;

    public static void ShowError(IntPtr ownerWindow, Exception exception) =>
        MessageBoxW(ownerWindow, Loc.F("UninstallErrorContent", exception.Message), Loc.T("UninstallErrorTitle"),
            MbIconError | MbSetForeground);

    public static async Task ExecuteAsync(bool restartExplorer)
    {
        var executablePath = GetExecutablePath();
        var installDirectory = GetInstallDirectory(executablePath);
        var localAppDataDirectory = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "WatermarkGuard");
        var extractionDirectory = GetSingleFileExtractionDirectory(installDirectory);
        var singleFileMode = extractionDirectory is not null;

        // All security preflight checks happen before any setting or file is removed.
        if (IsReparsePoint(installDirectory))
            throw new InvalidOperationException(Loc.F("UninstallReparsePoint", installDirectory));
        if (!CanWriteDirectory(installDirectory))
            throw new InvalidOperationException(Loc.F("UninstallRequiresElevation", installDirectory));
        if (extractionDirectory is not null && IsReparsePoint(extractionDirectory))
            throw new InvalidOperationException(Loc.F("UninstallReparsePoint", extractionDirectory));
        if (Directory.Exists(localAppDataDirectory) && IsReparsePoint(localAppDataDirectory))
            throw new InvalidOperationException(Loc.F("UninstallReparsePoint", localAppDataDirectory));
        if (!singleFileMode)
            ValidateDedicatedInstallDirectory(installDirectory);
        var powerShellPath = GetPowerShellPath();

        var restoreValue = ValidateSavedSvsvcSetting();
        StopOtherInstances(executablePath, extractionDirectory);

        if (restoreValue is not null)
        {
            try
            {
                await SvsvcSettings.SetStartValueElevatedAsync(restoreValue.Value);
            }
            catch (Exception ex)
            {
                throw new InvalidOperationException(Loc.F("UninstallSvsvcRestoreFailed", ex.Message), ex);
            }
            SvsvcSettings.ClearSavedStartValue();
        }

        try { StartupRegistration.SetEnabled(false); }
        catch { /* Best effort; the per-user preferences key is removed below. */ }

        DeleteRegistryTree(@"Software\XZDDev\WatermarkGuard");
        DeleteEmptyRegistryKey(@"Software\XZDDev");
        DeleteRegistryTree(@"Software\WatermarkGuard");

        TryDeleteDirectory(localAppDataDirectory);

        ScheduleCleanup(singleFileMode, installDirectory, executablePath, extractionDirectory, powerShellPath);
        if (restartExplorer) RestartExplorer();
    }

    private static bool HasArgument(string expected) =>
        Environment.GetCommandLineArgs().Skip(1)
            .Any(argument => string.Equals(argument, expected, StringComparison.OrdinalIgnoreCase));

    private static int? ValidateSavedSvsvcSetting()
    {
        var savedStart = SvsvcSettings.ReadSavedStartValue();
        if (savedStart is null) return null;

        if (!SvsvcSettings.IsValidStartValue(savedStart.Value))
            throw new InvalidOperationException(Loc.F("UninstallSvsvcRestoreInvalid", savedStart.Value));

        var currentStart = SvsvcSettings.ReadStartValue();
        if (currentStart == savedStart.Value)
        {
            SvsvcSettings.ClearSavedStartValue();
            return null;
        }
        if (currentStart != 4)
            throw new InvalidOperationException(Loc.F("UninstallSvsvcRestoreStateChanged", currentStart, savedStart.Value));
        return savedStart.Value;
    }

    private static string GetInstallDirectory(string executablePath)
    {
        var directory = Path.GetDirectoryName(executablePath);
        if (string.IsNullOrWhiteSpace(directory))
            throw new InvalidOperationException(Loc.T("UninstallInstallDirectoryMissing"));

        directory = Path.GetFullPath(directory);
        var trimmed = directory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        var root = (Path.GetPathRoot(directory) ?? string.Empty)
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        if (trimmed.Length == 0 || string.Equals(trimmed, root, StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException(Loc.T("UninstallRefusingRootDirectory"));

        return trimmed;
    }

    private static string GetExecutablePath()
    {
        var buffer = new StringBuilder(1024);
        var length = GetModuleFileNameW(IntPtr.Zero, buffer, (uint)buffer.Capacity);
        if (length > 0 && length < buffer.Capacity) return buffer.ToString(0, (int)length);
        return Environment.ProcessPath ?? throw new InvalidOperationException(Loc.T("UninstallInstallDirectoryMissing"));
    }

    private static string? GetSingleFileExtractionDirectory(string installDirectory)
    {
        var baseDirectory = Path.GetFullPath(AppContext.BaseDirectory)
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        if (string.Equals(baseDirectory, installDirectory, StringComparison.OrdinalIgnoreCase)) return null;

        var tempRoot = Path.GetFullPath(Path.GetTempPath())
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        if (!baseDirectory.StartsWith(tempRoot + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase))
            return null;
        // Only clean the single-file extraction folder, which lives under <temp>\.net\WatermarkGuard\<hash>.
        if (!baseDirectory.Split(Path.DirectorySeparatorChar)
                .Any(part => part.Equals("WatermarkGuard", StringComparison.OrdinalIgnoreCase)))
            return null;
        return baseDirectory;
    }

    private static void ValidateDedicatedInstallDirectory(string installDirectory)
    {
        var manifestPath = Path.GetFullPath(Path.Combine(installDirectory, PayloadManifestName));
        if (!File.Exists(manifestPath))
            throw new InvalidOperationException(Loc.T("UninstallPayloadManifestMissing"));
        if (IsReparsePoint(manifestPath))
            throw new InvalidOperationException(Loc.F("UninstallReparsePoint", manifestPath));

        var directoryPrefix = installDirectory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)
                              + Path.DirectorySeparatorChar;
        var expectedFiles = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { manifestPath };
        var expectedDirectories = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        foreach (var rawLine in File.ReadAllLines(manifestPath))
        {
            var line = rawLine.Trim().TrimStart('\uFEFF');
            if (line.Length == 0) continue;
            if (Path.IsPathRooted(line) || line.Contains(':') || line.Contains('"'))
                throw new InvalidOperationException(Loc.F("UninstallPayloadManifestInvalid", rawLine));

            var relative = line.Replace(Path.AltDirectorySeparatorChar, Path.DirectorySeparatorChar);
            if (relative.Split(Path.DirectorySeparatorChar).Any(part => part == ".."))
                throw new InvalidOperationException(Loc.F("UninstallPayloadManifestInvalid", rawLine));

            var fullPath = Path.GetFullPath(Path.Combine(installDirectory, relative));
            if (!fullPath.StartsWith(directoryPrefix, StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException(Loc.F("UninstallPayloadManifestInvalid", rawLine));
            if (!expectedFiles.Add(fullPath)) continue;

            var parent = Path.GetDirectoryName(fullPath);
            while (parent is not null && parent.StartsWith(directoryPrefix, StringComparison.OrdinalIgnoreCase))
            {
                expectedDirectories.Add(parent);
                parent = Path.GetDirectoryName(parent);
            }
        }

        if (!expectedFiles.Contains(Path.GetFullPath(Path.Combine(installDirectory, "WatermarkGuard.exe"))) ||
            !expectedFiles.Contains(Path.GetFullPath(Path.Combine(installDirectory, "WatermarkGuard.dll"))))
            throw new InvalidOperationException(Loc.T("UninstallPayloadManifestIncomplete"));

        var unexpected = new List<string>();
        WalkDirectoryForUnexpectedItems(installDirectory, installDirectory, expectedFiles, expectedDirectories, unexpected);
        if (unexpected.Count > 0)
        {
            var sample = string.Join(", ", unexpected.Take(12));
            if (unexpected.Count > 12) sample += ", …";
            throw new InvalidOperationException(Loc.F("UninstallUnexpectedItems", sample, installDirectory));
        }
    }

    private static void WalkDirectoryForUnexpectedItems(string root, string directory,
        HashSet<string> expectedFiles, HashSet<string> expectedDirectories, List<string> unexpected)
    {
        var options = new EnumerationOptions
        {
            RecurseSubdirectories = false,
            IgnoreInaccessible = false,
            AttributesToSkip = 0
        };
        foreach (var entry in Directory.EnumerateFileSystemEntries(directory, "*", options))
        {
            var fullPath = Path.GetFullPath(entry);
            if (IsReparsePoint(fullPath))
                throw new InvalidOperationException(Loc.F("UninstallReparsePoint", fullPath));

            var relative = Path.GetRelativePath(root, fullPath);
            if ((File.GetAttributes(fullPath) & FileAttributes.Directory) != 0)
            {
                if (!expectedDirectories.Contains(fullPath))
                {
                    unexpected.Add(relative + Path.DirectorySeparatorChar);
                    continue;
                }
                WalkDirectoryForUnexpectedItems(root, fullPath, expectedFiles, expectedDirectories, unexpected);
            }
            else if (!expectedFiles.Contains(fullPath))
            {
                unexpected.Add(relative);
            }
        }
    }

    private static bool IsUnderDirectory(string path, string directory)
    {
        var prefix = directory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar)
                     + Path.DirectorySeparatorChar;
        return path.StartsWith(prefix, StringComparison.OrdinalIgnoreCase);
    }

    private static void StopOtherInstances(string executablePath, string? extractionDirectory)
    {
        var remaining = new List<string>();
        foreach (var process in Process.GetProcessesByName("WatermarkGuard"))
        {
            using (process)
            {
                if (process.Id == Environment.ProcessId) continue;

                string? imagePath = null;
                try { imagePath = process.MainModule?.FileName; }
                catch { /* Process cannot be inspected; leave it alone. */ }
                if (string.IsNullOrEmpty(imagePath)) continue;

                imagePath = Path.GetFullPath(imagePath);
                var sameExecutable = string.Equals(imagePath, executablePath, StringComparison.OrdinalIgnoreCase);
                var sameExtraction = extractionDirectory is not null && IsUnderDirectory(imagePath, extractionDirectory);
                if (!sameExecutable && !sameExtraction) continue;

                try { process.Kill(); }
                catch { /* Reported below if it stays alive. */ }
                try
                {
                    if (!process.WaitForExit(5000))
                        remaining.Add(process.Id.ToString(CultureInfo.InvariantCulture));
                }
                catch
                {
                    remaining.Add(process.Id.ToString(CultureInfo.InvariantCulture));
                }
            }
        }

        if (remaining.Count > 0)
            throw new InvalidOperationException(Loc.F("UninstallOtherInstancesRunning", string.Join(", ", remaining)));
    }

    private static string GetPowerShellPath()
    {
        var path = Path.Combine(Environment.SystemDirectory, "WindowsPowerShell", "v1.0", "powershell.exe");
        if (!File.Exists(path))
            throw new InvalidOperationException(Loc.F("UninstallHelperStartFailed", path));
        return path;
    }

    private static void DeleteRegistryTree(string subKeyPath)
    {
        try
        {
            Registry.CurrentUser.DeleteSubKeyTree(subKeyPath, throwOnMissingSubKey: false);
        }
        catch (Exception ex)
        {
            throw new InvalidOperationException(Loc.F("UninstallRegistryDeleteFailed", subKeyPath, ex.Message), ex);
        }
    }

    private static void DeleteEmptyRegistryKey(string subKeyPath)
    {
        bool isEmpty;
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(subKeyPath, writable: true);
            isEmpty = key is not null && key.SubKeyCount == 0 && key.ValueCount == 0;
        }
        catch
        {
            return;
        }
        if (!isEmpty) return;

        try { Registry.CurrentUser.DeleteSubKey(subKeyPath, throwOnMissingSubKey: false); }
        catch { /* Leftover empty parent keys are harmless. */ }
    }

    private static void TryDeleteDirectory(string path)
    {
        if (!Directory.Exists(path)) return;
        if (IsReparsePoint(path)) return;
        for (var attempt = 0; attempt < 3; attempt++)
        {
            try
            {
                Directory.Delete(path, recursive: true);
                return;
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                Thread.Sleep(150);
            }
        }
    }

    private static void ScheduleCleanup(bool singleFileMode, string installDirectory,
        string executablePath, string? extractionDirectory, string powerShellPath)
    {
        // The script travels on the command line; no writable script file is created.
        // Paths travel in environment variables inherited at process creation.
        var script = """
            $ErrorActionPreference = 'SilentlyContinue'
            for ($attempt = 0; $attempt -lt 120; $attempt++) {
                if (-not (Get-Process -Id ([int]$env:WG_PID) -ErrorAction SilentlyContinue)) { break }
                Start-Sleep -Milliseconds 250
            }
            for ($attempt = 0; $attempt -lt 30; $attempt++) {
                $pending = $false
                if ($env:WG_SINGLE -eq '1') {
                    if ($env:WG_EXE -and (Test-Path -LiteralPath $env:WG_EXE)) {
                        Remove-Item -LiteralPath $env:WG_EXE -Force
                        if (Test-Path -LiteralPath $env:WG_EXE) { $pending = $true }
                    }
                    if ($env:WG_EXTRACT -and (Test-Path -LiteralPath $env:WG_EXTRACT)) {
                        Remove-Item -LiteralPath $env:WG_EXTRACT -Recurse -Force
                        if (Test-Path -LiteralPath $env:WG_EXTRACT) { $pending = $true }
                    }
                    if (-not $pending -and (Test-Path -LiteralPath $env:WG_DIR)) {
                        Remove-Item -LiteralPath $env:WG_DIR -Force
                    }
                } else {
                    if ($env:WG_DIR -and (Test-Path -LiteralPath $env:WG_DIR)) {
                        Remove-Item -LiteralPath $env:WG_DIR -Recurse -Force
                        if (Test-Path -LiteralPath $env:WG_DIR) { $pending = $true }
                    }
                }
                if (-not $pending) { break }
                Start-Sleep -Milliseconds 300
            }
            """;

        var startInfo = new ProcessStartInfo(powerShellPath)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            WindowStyle = ProcessWindowStyle.Hidden,
            WorkingDirectory = Path.GetTempPath(),
            Arguments = $"-NoProfile -NonInteractive -WindowStyle Hidden -Command \"{script}\""
        };
        startInfo.Environment["WG_PID"] = Environment.ProcessId.ToString(CultureInfo.InvariantCulture);
        startInfo.Environment["WG_SINGLE"] = singleFileMode ? "1" : "0";
        startInfo.Environment["WG_DIR"] = installDirectory;
        startInfo.Environment["WG_EXE"] = singleFileMode ? executablePath : string.Empty;
        startInfo.Environment["WG_EXTRACT"] = extractionDirectory ?? string.Empty;

        Process? helper;
        try
        {
            helper = Process.Start(startInfo);
        }
        catch (Exception ex) when (ex is Win32Exception or InvalidOperationException or IOException)
        {
            throw new InvalidOperationException(Loc.F("UninstallHelperStartFailed", ex.Message), ex);
        }
        if (helper is null)
            throw new InvalidOperationException(Loc.F("UninstallHelperStartFailed", "Process.Start returned null."));
        helper.Dispose();
    }

    private static bool IsReparsePoint(string path)
    {
        try
        {
            return (File.GetAttributes(path) & FileAttributes.ReparsePoint) != 0;
        }
        catch
        {
            return false;
        }
    }

    private static bool CanWriteDirectory(string directory)
    {
        try
        {
            var probePath = Path.Combine(directory, ".uninstall-probe-" + Guid.NewGuid().ToString("N"));
            using var stream = new FileStream(probePath, FileMode.CreateNew, FileAccess.Write, FileShare.None, 1, FileOptions.DeleteOnClose);
            return true;
        }
        catch
        {
            return false;
        }
    }

    private static void RestartExplorer()
    {
        foreach (var process in Process.GetProcessesByName("explorer"))
        {
            try { process.Kill(); }
            catch { /* Explorer may already be exiting. */ }
            finally { process.Dispose(); }
        }

        Thread.Sleep(800);
        if (Process.GetProcessesByName("explorer").Length == 0)
        {
            var explorerPath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe");
            try { Process.Start(new ProcessStartInfo(explorerPath) { UseShellExecute = true }); }
            catch { /* Windows typically restarts Explorer on its own. */ }
        }
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int MessageBoxW(IntPtr owner, string text, string caption, uint type);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern uint GetModuleFileNameW(IntPtr module, StringBuilder fileName, uint size);
}
