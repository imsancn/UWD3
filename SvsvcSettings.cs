using Microsoft.Win32;
using System.Diagnostics;

namespace WatermarkGuard;

/// <summary>Reads and updates the Spot Verifier (svsvc) service startup value and remembers the original value for restore.</summary>
internal static class SvsvcSettings
{
    private const string ServiceRegistryPath = @"SYSTEM\CurrentControlSet\Services\svsvc";
    private const string UserSettingsPath = @"Software\WatermarkGuard";
    private const string OriginalStartValueName = "SvsvcOriginalStart";

    public static int ReadStartValue()
    {
        using var key = Registry.LocalMachine.OpenSubKey(ServiceRegistryPath, writable: false)
            ?? throw new InvalidOperationException(Loc.T("SvsvcKeyNotFound"));
        return (int)(key.GetValue("Start") ?? throw new InvalidOperationException(Loc.T("SvsvcStartValueNotFound")));
    }

    public static bool HasSavedStartValue() => ReadSavedStartValue() is not null;

    public static int? ReadSavedStartValue()
    {
        using var key = Registry.CurrentUser.OpenSubKey(UserSettingsPath, writable: false);
        var value = key?.GetValue(OriginalStartValueName);
        return value is int startValue ? startValue : null;
    }

    public static void SaveStartValue(int value)
    {
        using var key = Registry.CurrentUser.CreateSubKey(UserSettingsPath, writable: true)
            ?? throw new InvalidOperationException(Loc.T("SettingsKeyOpenFailed"));
        key.SetValue(OriginalStartValueName, value, RegistryValueKind.DWord);
    }

    public static void ClearSavedStartValue()
    {
        using var key = Registry.CurrentUser.OpenSubKey(UserSettingsPath, writable: true);
        key?.DeleteValue(OriginalStartValueName, throwOnMissingValue: false);
    }

    public static bool IsValidStartValue(int value) => value is 2 or 3 or 4;

    public static async Task SetStartValueElevatedAsync(int value)
    {
        if (!IsValidStartValue(value))
            throw new ArgumentOutOfRangeException(nameof(value), value, Loc.T("SvsvcInvalidStartValue"));

        var regExe = Path.Combine(Environment.SystemDirectory, "reg.exe");
        var startInfo = new ProcessStartInfo(regExe)
        {
            UseShellExecute = true,
            Verb = "runas",
            Arguments = $"add HKLM\\{ServiceRegistryPath} /v Start /t REG_DWORD /d {value} /f",
            WindowStyle = ProcessWindowStyle.Hidden
        };
        using var process = Process.Start(startInfo) ?? throw new InvalidOperationException(Loc.T("ElevatedCommandStartFailed"));
        await process.WaitForExitAsync();
        if (process.ExitCode != 0)
            throw new InvalidOperationException(Loc.F("ElevatedCommandExitCode", process.ExitCode));
    }
}
