using Microsoft.Win32;
using System.Diagnostics;
using System.Security;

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

    private static int? ReadPreference()
    {
        using var preferences = Registry.CurrentUser.OpenSubKey(PreferencesKey, writable: false);
        return preferences?.GetValue(StartWithWindowsPreference) is int value ? value : null;
    }

    /// <summary>
    /// Enables sign-in startup on first run unless the user already made a choice.
    /// When startup is on, the Run command is re-synced with the current executable
    /// path on every launch: moving, renaming or replacing UWD3.exe would otherwise
    /// leave the Run entry pointing at an old path and sign-in auto-start would
    /// silently fail.
    /// </summary>
    public static void EnsureConfigured()
    {
        try
        {
            var preference = ReadPreference();
            if (preference is null)
            {
                SetEnabled(true);
                return;
            }
            if (preference != 1) return;

            var expected = BuildCommand();
            if (expected is null) return;
            using var key = Registry.CurrentUser.OpenSubKey(RunKey, writable: true)
                ?? Registry.CurrentUser.CreateSubKey(RunKey, writable: true);
            if (key is null) return;
            var current = key.GetValue(ValueName) as string;
            if (string.Equals(current, expected, StringComparison.OrdinalIgnoreCase)) return;
            // The entry follows the executable that was most recently started, so a
            // moved, renamed or replaced UWD3.exe never leaves a stale sign-in command.
            key.SetValue(ValueName, expected);
            DiagnosticsLog.Write($"Sign-in command updated to {expected} (was {(current is null ? "missing" : current)}).");
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or SecurityException or
                                       InvalidOperationException or System.ComponentModel.Win32Exception)
        {
            // Startup itself should still succeed if the Run key cannot be written.
            DiagnosticsLog.Write($"Sign-in command could not be updated: {ex.GetType().Name}: {ex.Message}");
        }
    }

    public static void SetEnabled(bool enabled)
    {
        using var key = Registry.CurrentUser.CreateSubKey(RunKey, writable: true);
        if (enabled)
        {
            // Sign-in starts silently in the tray; the window stays out of the way until opened.
            key.SetValue(ValueName, BuildCommand() ?? throw new InvalidOperationException(Loc.T("StartupExecutableNotFound")));
        }
        else
        {
            key.DeleteValue(ValueName, throwOnMissingValue: false);
        }

        using var preferences = Registry.CurrentUser.CreateSubKey(PreferencesKey, writable: true);
        preferences.SetValue(StartWithWindowsPreference, enabled ? 1 : 0, RegistryValueKind.DWord);
    }

    private static string? BuildCommand()
    {
        var path = Environment.ProcessPath ?? Process.GetCurrentProcess().MainModule?.FileName;
        return string.IsNullOrWhiteSpace(path) ? null : $"\"{path}\" --background";
    }
}
