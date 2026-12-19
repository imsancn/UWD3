using Microsoft.UI.Xaml;
using System.Runtime.InteropServices;

namespace UWD3;

public partial class App : Microsoft.UI.Xaml.Application
{
    private MainWindow? _window;
    private BackgroundSession? _background;

    public App()
    {
        InitializeComponent();
    }

    private static bool IsBackgroundStart() => Environment.GetCommandLineArgs().Skip(1)
        .Any(argument => argument.Equals("--background", StringComparison.OrdinalIgnoreCase));

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            if (Uninstaller.IsUninstallRequest())
            {
                var silent = Uninstaller.IsSilentRequest();
                if (!silent && !Uninstaller.Confirm(IntPtr.Zero))
                {
                    Environment.Exit(0);
                    return;
                }
                var restartExplorer = !silent || Uninstaller.IsRestartExplorerRequest();
                try
                {
                    Task.Run(() => Uninstaller.ExecuteAsync(restartExplorer)).GetAwaiter().GetResult();
                    Environment.Exit(0);
                }
                catch (Exception uninstallException)
                {
                    Uninstaller.ShowError(IntPtr.Zero, uninstallException);
                    Environment.Exit(1);
                }
                return;
            }

            StartupRegistration.EnsureConfigured();
            var background = IsBackgroundStart();
            DiagnosticsLog.Write($"Starting UWD3 {typeof(App).Assembly.GetName().Version} " +
                $"({RuntimeInformation.ProcessArchitecture}), mode={(background ? "background" : "window")}, " +
                $"path={Environment.ProcessPath}");
            if (background)
            {
                // Sign-in start stays a native tray host plus monitor; the WinUI window is
                // only created if the user opens the app from the tray icon.
                _background = new BackgroundSession(ShowMainWindow);
            }
            else
            {
                ShowMainWindow();
            }
        }
        catch (Exception ex)
        {
            var line = ex.GetType().GetProperty("LineNumber")?.GetValue(ex);
            var position = ex.GetType().GetProperty("LinePosition")?.GetValue(ex);
            var location = line is not null || position is not null
                ? "\n" + Loc.F("StartupErrorLocation", line ?? "?", position ?? "?")
                : string.Empty;
            var details = $"{ex}{location}\nHRESULT: 0x{ex.HResult:X8}";
            DiagnosticsLog.Write($"Startup failed: {details}");
            MessageBoxW(IntPtr.Zero, Loc.F("StartupFailedMessage", details), Loc.T("StartupFailedCaption"), 0x10);
            Environment.Exit(1);
        }
    }

    private void ShowMainWindow()
    {
        var background = _background;
        _background = null;
        background?.Dispose();
        _window = new MainWindow();
        _window.Activate();
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int MessageBoxW(IntPtr owner, string text, string caption, uint type);
}
