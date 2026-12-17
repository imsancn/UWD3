using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Win32;
using Windows.Management.Deployment;

namespace UWD3;

internal sealed record WindowsSpecsInfo(
    string Edition,
    string DisplayVersion,
    string InstallDate,
    string EvaluationEndDate,
    string OsBuild,
    string ExperiencePackVersion);

/// <summary>Reads the same machine-readable fields that Settings shows under Windows specifications.</summary>
internal static class WindowsSpecsReader
{
    private const string CurrentVersionKey = @"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    private const string ExperiencePackFamilyName = "MicrosoftWindows.Client.CBS_cw5n1h2txyewy";

    public static WindowsSpecsInfo Read()
    {
        var edition = ReadEdition();
        var (displayVersion, installDate) = ReadCurrentVersionValues();
        return new WindowsSpecsInfo(
            edition,
            displayVersion,
            installDate,
            ReadEvaluationEndDate(),
            ReadOsBuild(),
            ReadExperiencePackVersion());
    }

    private static string ReadEdition()
    {
        try
        {
            var pointer = BrandingFormatString("%WINDOWS_LONG%");
            if (pointer != IntPtr.Zero)
            {
                var branding = Marshal.PtrToStringUni(pointer);
                if (!string.IsNullOrWhiteSpace(branding)) return branding.Trim();
            }
        }
        catch { /* Fall through to registry values. */ }

        try
        {
            using var key = Registry.LocalMachine.OpenSubKey(CurrentVersionKey, writable: false);
            var productName = key?.GetValue("ProductName") as string;
            if (!string.IsNullOrWhiteSpace(productName))
            {
                var build = ReadBuildNumber(key);
                if (build >= 22000 && productName.StartsWith("Windows 10", StringComparison.OrdinalIgnoreCase))
                    productName = "Windows 11" + productName["Windows 10".Length..];
                return productName;
            }
        }
        catch { /* Best effort. */ }
        return "—";
    }

    private static (string DisplayVersion, string InstallDate) ReadCurrentVersionValues()
    {
        try
        {
            using var key = Registry.LocalMachine.OpenSubKey(CurrentVersionKey, writable: false);
            if (key is null) return ("—", "—");

            var displayVersion = key.GetValue("DisplayVersion") as string
                ?? key.GetValue("ReleaseId") as string
                ?? string.Empty;
            if (string.IsNullOrWhiteSpace(displayVersion)) displayVersion = "—";

            var installDate = "—";
            if (key.GetValue("InstallDate") is int seconds && seconds > 0)
            {
                try
                {
                    installDate = DateTimeOffset.FromUnixTimeSeconds(seconds).LocalDateTime
                        .ToString("d", CultureInfo.CurrentCulture);
                }
                catch (ArgumentOutOfRangeException) { }
            }
            return (displayVersion.Trim(), installDate);
        }
        catch
        {
            return ("—", "—");
        }
    }

    private static string ReadOsBuild()
    {
        try
        {
            using var key = Registry.LocalMachine.OpenSubKey(CurrentVersionKey, writable: false);
            if (key is not null)
            {
                var build = key.GetValue("CurrentBuildNumber") as string ?? key.GetValue("CurrentBuild") as string;
                var ubr = key.GetValue("UBR");
                if (!string.IsNullOrWhiteSpace(build))
                    return ubr is int revision ? $"{build}.{revision}" : build.Trim();
            }
        }
        catch { /* Fall through. */ }
        return Environment.OSVersion.Version.ToString();
    }

    private static string ReadExperiencePackVersion()
    {
        try
        {
            var manager = new PackageManager();
            var package = manager.FindPackagesForUser(string.Empty, ExperiencePackFamilyName).FirstOrDefault();
            if (package is null) return string.Empty;
            var version = package.Id.Version;
            return $"{version.Major}.{version.Minor}.{version.Build}.{version.Revision}";
        }
        catch
        {
            return string.Empty;
        }
    }

    private static string ReadEvaluationEndDate()
    {
        const string valueName = "Kernel-ExpirationDate";
        var buffer = Marshal.StringToHGlobalUni(valueName);
        try
        {
            var name = new UnicodeString
            {
                Buffer = buffer,
                Length = (ushort)(valueName.Length * 2),
                MaximumLength = (ushort)((valueName.Length + 1) * 2)
            };
            var data = new byte[64];
            var status = NtQueryLicenseValue(ref name, out var type, data, (uint)data.Length, out var returned);
            // The value is REG_BINARY containing UTC year, month, day, hour, minute, second as six WORDs.
            if (status != 0 || type != 3 || returned < 12) return "—";

            var year = BitConverter.ToUInt16(data, 0);
            var month = BitConverter.ToUInt16(data, 2);
            var day = BitConverter.ToUInt16(data, 4);
            var hour = BitConverter.ToUInt16(data, 6);
            var minute = BitConverter.ToUInt16(data, 8);
            var second = BitConverter.ToUInt16(data, 10);
            if (year < 2000 || month is < 1 or > 12 || day is < 1 or > 31 || hour > 23 || minute > 59 || second > 59)
                return "—";
            try
            {
                var utc = new DateTime(year, month, day, hour, minute, second, DateTimeKind.Utc);
                return utc.ToLocalTime().ToString("g", CultureInfo.CurrentCulture);
            }
            catch (ArgumentOutOfRangeException)
            {
                return "—";
            }
        }
        catch
        {
            return "—";
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    private static int ReadBuildNumber(RegistryKey? key)
    {
        try
        {
            var build = key?.GetValue("CurrentBuildNumber") as string ?? key?.GetValue("CurrentBuild") as string;
            return int.TryParse(build, out var value) ? value : 0;
        }
        catch
        {
            return 0;
        }
    }

    [DllImport("winbrand.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr BrandingFormatString(string format);

    [StructLayout(LayoutKind.Sequential)]
    private struct UnicodeString
    {
        public ushort Length;
        public ushort MaximumLength;
        public IntPtr Buffer;
    }

    [DllImport("ntdll.dll")]
    private static extern int NtQueryLicenseValue(ref UnicodeString name, out uint type, byte[] data, uint length, out uint returnLength);
}
