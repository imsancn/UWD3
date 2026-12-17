using Microsoft.Win32;
using System.Diagnostics;

namespace UWD3;

internal static class StartupRegistration
{
    private const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string ValueName = "UWD3";
    private const string PreferencesKey = @"Software\XZDDev\UWD3";
    private const string StartWithWindowsPreference = "StartWithWindows";

    public static bool IsEnabled
    {
        get
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKey, writable: false);
            return key?.GetValue(ValueName) is string value && !string.IsNullOrWhiteSpace(value);
        }
    }

    private static bool HasPreference
    {
        get
        {
            using var preferences = Registry.CurrentUser.OpenSubKey(PreferencesKey, writable: false);
            return preferences?.GetValue(StartWithWindowsPreference) is int;
        }
    }

    /// <summary>Enables sign-in startup on first run unless the user already made a choice.</summary>
    public static void EnsureDefaultEnabled()
    {
        if (HasPreference) return;
        try { SetEnabled(true); }
        catch { /* startup itself should still succeed if the Run key cannot be written */ }
    }

    public static void SetEnabled(bool enabled)
    {
        using var key = Registry.CurrentUser.CreateSubKey(RunKey, writable: true);
        if (enabled)
        {
            var path = Environment.ProcessPath ?? Process.GetCurrentProcess().MainModule?.FileName
                ?? throw new InvalidOperationException(Loc.T("StartupExecutableNotFound"));
            // Sign-in starts silently in the tray; the window stays out of the way until opened.
            key.SetValue(ValueName, $"\"{path}\" --background");
        }
        else
        {
            key.DeleteValue(ValueName, throwOnMissingValue: false);
        }

        using var preferences = Registry.CurrentUser.CreateSubKey(PreferencesKey, writable: true);
        preferences.SetValue(StartWithWindowsPreference, enabled ? 1 : 0, RegistryValueKind.DWord);
    }
}
