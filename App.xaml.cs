using Microsoft.UI.Xaml;
using System.Runtime.InteropServices;

namespace WatermarkGuard;

public partial class App : Microsoft.UI.Xaml.Application
{
    private MainWindow? _window;

    public App()
    {
        InitializeComponent();
    }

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

            _window = new MainWindow();
            _window.Activate();
            var startInBackground = Environment.GetCommandLineArgs().Skip(1)
                .Any(argument => argument.Equals("--background", StringComparison.OrdinalIgnoreCase));
            if (StartupRegistration.IsStartMinimized || startInBackground)
                _window.HideToTray();
        }
        catch (Exception ex)
        {
            var line = ex.GetType().GetProperty("LineNumber")?.GetValue(ex);
            var position = ex.GetType().GetProperty("LinePosition")?.GetValue(ex);
            var location = line is not null || position is not null
                ? "\n" + Loc.F("StartupErrorLocation", line ?? "?", position ?? "?")
                : string.Empty;
            var details = $"{ex}{location}\nHRESULT: 0x{ex.HResult:X8}";
            MessageBoxW(IntPtr.Zero, Loc.F("StartupFailedMessage", details), Loc.T("StartupFailedCaption"), 0x10);
        }
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int MessageBoxW(IntPtr owner, string text, string caption, uint type);
}
