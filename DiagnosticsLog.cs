namespace UWD3;

/// <summary>
/// Small append-only diagnostic log under %LOCALAPPDATA%\UWD3\logs so sign-in
/// starts can be troubleshot without a debugger attached to the user session.
/// </summary>
internal static class DiagnosticsLog
{
    private const long MaxBytes = 256 * 1024;
    private static readonly object Gate = new();
    private static readonly string Folder = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "UWD3", "logs");

    public static string FilePath { get; } = Path.Combine(Folder, "uwd3.log");

    public static void Write(string message)
    {
        try
        {
            lock (Gate)
            {
                Directory.CreateDirectory(Folder);
                var info = new FileInfo(FilePath);
                if (info.Exists && info.Length > MaxBytes)
                    File.Move(FilePath, FilePath + ".old", true);
                File.AppendAllText(FilePath,
                    $"{DateTime.Now:yyyy-MM-dd HH:mm:ss.fff} [{Environment.ProcessId}] {message}{Environment.NewLine}");
            }
        }
        catch
        {
            // Diagnostics must never interfere with watermark handling.
        }
    }
}
