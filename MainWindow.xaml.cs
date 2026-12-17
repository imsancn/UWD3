using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Windowing;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Security.Principal;
using Windows.Storage;

namespace WatermarkGuard;

public sealed partial class MainWindow : Window
{
    private readonly ExplorerMonitor _monitor = new();
    private readonly TrayHost _tray;
    private readonly string? _version;
    private StatusReport _lastStatus = StatusReport.Starting;
    private SvsvcStatus _svsvcStatus = new(SvsvcStatusKind.Current, 0, false, string.Empty);
    private bool _loading;
    private bool _allowClose;

    private enum SvsvcStatusKind
    {
        Current,
        Disabled,
        Restored,
        NoSavedValue,
        ReadFailed,
        ChangeFailed,
        RestoreFailed
    }

    private readonly record struct SvsvcStatus(SvsvcStatusKind Kind, int Value = 0, bool HasSaved = false, string Detail = "");

    public MainWindow()
    {
        InitializeComponent();
        _ = LoadHeaderIconAsync();
        _version = typeof(MainWindow).Assembly.GetName().Version?.ToString(3);
        var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "WatermarkGuard.ico");
        AppWindow.SetIcon(iconPath);
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        var dpiScale = GetDpiForWindow(hwnd) / 96.0;
        AppWindow.Resize(new Windows.Graphics.SizeInt32(
            (int)Math.Round(640 * dpiScale),
            (int)Math.Round(660 * dpiScale)));
        _tray = new TrayHost(hwnd, ShowWindow,
            () => DispatcherQueue.TryEnqueue(UninstallFromTray),
            () => DispatcherQueue.TryEnqueue(() => { _allowClose = true; Close(); }));
        _tray.Show();
        _loading = true;
        ApplySwitch.IsOn = true;
        PersistenceSwitch.IsOn = StartupRegistration.IsEnabled;
        StartMinimizedSwitch.IsOn = StartupRegistration.IsStartMinimized;
        UpdateSvsvcStatus();
        ApplyLanguage();
        _loading = false;
        _monitor.StatusChanged += Monitor_StatusChanged;
        _monitor.Start();
        Closed += (_, _) => { _monitor.Dispose(); _tray.Dispose(); };
        AppWindow.Closing += (_, e) =>
        {
            if (_allowClose) return;
            e.Cancel = true;
            AppWindow.Hide();
        };
    }

    public void HideToTray() => AppWindow.Hide();

    private async Task LoadHeaderIconAsync()
    {
        try
        {
            var file = await StorageFile.GetFileFromPathAsync(Path.Combine(AppContext.BaseDirectory, "Assets", "WatermarkGuardIcon.png"));
            using var stream = await file.OpenReadAsync();
            var image = new BitmapImage();
            await image.SetSourceAsync(stream);
            HeaderIcon.Source = image;
        }
        catch (Exception ex)
        {
            SetStatus(StatusReport.Custom(Loc.F("StatusIconLoadFailed", ex.Message)));
        }
    }

    private static bool IsAdministrator()
    {
        using var identity = WindowsIdentity.GetCurrent();
        return new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
    }

    private void ApplyLanguage()
    {
        Title = Loc.T("AppName");
        AutomationProperties.SetName(HeaderIcon, Loc.T("HeaderIconName"));
        HeaderTitleText.Text = Loc.T("AppName");
        SubtitleText.Text = Loc.T("Subtitle");
        StatusCardTitleText.Text = Loc.T("CurrentStatus");
        SettingsButton.Content = Loc.T("OpenInsiderSettings");
        ActivationSettingsButton.Content = Loc.T("OpenActivationSettings");
        ApplySwitch.Header = Loc.T("ApplySwitchHeader");
        ApplySwitch.OnContent = Loc.T("ToggleOn");
        ApplySwitch.OffContent = Loc.T("ToggleOff");
        PersistenceSwitch.Header = Loc.T("KeepActiveHeader");
        PersistenceSwitch.OnContent = Loc.T("ToggleOn");
        PersistenceSwitch.OffContent = Loc.T("ToggleOff");
        StartMinimizedSwitch.Header = Loc.T("StartMinimizedHeader");
        StartMinimizedSwitch.OnContent = Loc.T("ToggleOn");
        StartMinimizedSwitch.OffContent = Loc.T("ToggleOff");
        BetaCardTitleText.Text = Loc.T("BetaCardTitle");
        BetaCardDescriptionText.Text = Loc.T("BetaCardDescription");
        DisableActivationWatermarkButton.Content = Loc.T("SetSvsvcDisabled");
        RestoreSvsvcButton.Content = Loc.T("RestorePreviousSetting");
        CaveatInfoBar.Title = Loc.T("CaveatTitle");
        CaveatInfoBar.Message = Loc.T("CaveatMessage");
        FooterNoteText.Text = Loc.T("FooterNote");
        VersionText.Text = Loc.F("Version", _version ?? Loc.T("VersionUnknown"));
        CreatedByText.Text = Loc.T("CreatedBy");
        InspiredByLink.Content = Loc.T("InspiredBy");
        LanguageLabelText.Text = Loc.T("LanguageLabel");
        LanguageSystemItem.Content = Loc.T("LanguageSystem");
        LanguageEnglishItem.Content = Loc.T("LanguageEnglish");
        LanguageChineseItem.Content = Loc.T("LanguageChinese");
        LanguageComboBox.SelectedIndex = (int)Loc.Preference;
        SystemText.Text = Loc.F("SystemInfo", Environment.OSVersion.Version,
            RuntimeInformation.ProcessArchitecture,
            Loc.T(IsAdministrator() ? "RoleAdministrator" : "RoleStandardUser"));
        RenderStatus();
        RenderSvsvcStatus();
    }

    private void LanguageComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_loading || LanguageComboBox.SelectedIndex < 0) return;
        var preference = (AppLanguage)LanguageComboBox.SelectedIndex;
        if (preference == Loc.Preference) return;
        Loc.SetPreference(preference);
        ApplyLanguage();
    }

    private void Monitor_StatusChanged(object? sender, StatusReport report) =>
        DispatcherQueue.TryEnqueue(() => SetStatus(report));

    private async void ApplySwitch_Toggled(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        if (ApplySwitch.IsOn)
        {
            SetStatus(StatusReport.LookingForRoutine);
            _monitor.Start();
            return;
        }

        ApplySwitch.IsEnabled = false;
        try
        {
            _monitor.Stop();
            SetStatus(StatusReport.Restoring);
            var result = await _monitor.RestoreAsync();
            if (result.Kind is StatusKind.Restored or StatusKind.AlreadyRestored or
                StatusKind.ExplorerNotRunning or StatusKind.ExplorerExited)
            {
                SetStatus(result);
                return;
            }

            // Restoration failed: keep the actual applied state and resume monitoring.
            _loading = true;
            ApplySwitch.IsOn = true;
            _loading = false;
            SetStatus(result);
            _monitor.Start();
        }
        finally
        {
            ApplySwitch.IsEnabled = true;
        }
    }

    private void SetStatus(StatusReport report)
    {
        _lastStatus = report;
        RenderStatus();
    }

    private void RenderStatus()
    {
        StatusText.Text = _lastStatus.GetSummary();
        var detail = _lastStatus.GetDetail();
        StatusDetailText.Text = detail;
        StatusDetailText.Visibility = string.IsNullOrWhiteSpace(detail) ? Visibility.Collapsed : Visibility.Visible;
    }

    private void PersistenceSwitch_Toggled(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        try
        {
            StartupRegistration.SetEnabled(PersistenceSwitch.IsOn);
        }
        catch (Exception ex)
        {
            _loading = true;
            PersistenceSwitch.IsOn = StartupRegistration.IsEnabled;
            _loading = false;
            SetStatus(StatusReport.Custom(Loc.F("StatusSignInSettingFailed", ex.Message)));
        }
    }

    private void StartMinimizedSwitch_Toggled(object sender, RoutedEventArgs e)
    {
        if (_loading) return;
        try
        {
            StartupRegistration.SetStartMinimized(StartMinimizedSwitch.IsOn);
        }
        catch (Exception ex)
        {
            _loading = true;
            StartMinimizedSwitch.IsOn = StartupRegistration.IsStartMinimized;
            _loading = false;
            SetStatus(StatusReport.Custom(Loc.F("StatusStartMinimizedSettingFailed", ex.Message)));
        }
    }

    private void SettingsButton_Click(object sender, RoutedEventArgs e) =>
        Process.Start(new ProcessStartInfo("ms-settings:windowsinsiderprogram") { UseShellExecute = true });

    private void ActivationSettingsButton_Click(object sender, RoutedEventArgs e) =>
        Process.Start(new ProcessStartInfo("ms-settings:activation") { UseShellExecute = true });

    private async void DisableActivationWatermarkButton_Click(object sender, RoutedEventArgs e)
    {
        var confirmation = new ContentDialog
        {
            XamlRoot = Content.XamlRoot,
            Title = Loc.T("BetaDialogTitle"),
            Content = Loc.T("BetaDialogContent"),
            PrimaryButtonText = Loc.T("BetaDialogPrimary"),
            CloseButtonText = Loc.T("BetaDialogCancel"),
            DefaultButton = ContentDialogButton.Close
        };
        if (await confirmation.ShowAsync() != ContentDialogResult.Primary) return;

        try
        {
            if (!SvsvcSettings.HasSavedStartValue())
                SvsvcSettings.SaveStartValue(SvsvcSettings.ReadStartValue());

            await SvsvcSettings.SetStartValueElevatedAsync(4);
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.Disabled);
            RenderSvsvcStatus();
            UpdateRestoreButton();
        }
        catch (Exception ex)
        {
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.ChangeFailed, Detail: ex.Message);
            RenderSvsvcStatus();
        }
    }

    private async void RestoreSvsvcButton_Click(object sender, RoutedEventArgs e)
    {
        var originalStart = SvsvcSettings.ReadSavedStartValue();
        if (originalStart is null)
        {
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.NoSavedValue);
            RenderSvsvcStatus();
            return;
        }

        try
        {
            await SvsvcSettings.SetStartValueElevatedAsync(originalStart.Value);
            SvsvcSettings.ClearSavedStartValue();
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.Restored, originalStart.Value);
            RenderSvsvcStatus();
            UpdateRestoreButton();
        }
        catch (Exception ex)
        {
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.RestoreFailed, Detail: ex.Message);
            RenderSvsvcStatus();
        }
    }

    private void UpdateSvsvcStatus()
    {
        try
        {
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.Current, SvsvcSettings.ReadStartValue(), SvsvcSettings.HasSavedStartValue());
        }
        catch (Exception ex)
        {
            _svsvcStatus = new SvsvcStatus(SvsvcStatusKind.ReadFailed, Detail: ex.Message);
        }
        RenderSvsvcStatus();
        UpdateRestoreButton();
    }

    private void RenderSvsvcStatus()
    {
        SvsvcStatusText.Text = _svsvcStatus.Kind switch
        {
            SvsvcStatusKind.Current => Loc.F("SvsvcCurrent", _svsvcStatus.Value,
                Loc.T(_svsvcStatus.HasSaved ? "SvsvcSavedAvailable" : "SvsvcSavedNotSet")),
            SvsvcStatusKind.Disabled => Loc.T("SvsvcDisabled"),
            SvsvcStatusKind.Restored => Loc.F("SvsvcRestored", _svsvcStatus.Value),
            SvsvcStatusKind.NoSavedValue => Loc.T("SvsvcNoSavedValue"),
            SvsvcStatusKind.ReadFailed => Loc.F("SvsvcReadFailed", _svsvcStatus.Detail),
            SvsvcStatusKind.ChangeFailed => Loc.F("SvsvcChangeFailed", _svsvcStatus.Detail),
            SvsvcStatusKind.RestoreFailed => Loc.F("SvsvcRestoreFailed", _svsvcStatus.Detail),
            _ => string.Empty
        };
    }

    private void UpdateRestoreButton() =>
        RestoreSvsvcButton.IsEnabled = SvsvcSettings.HasSavedStartValue();

    private async void UninstallFromTray()
    {
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        if (!Uninstaller.Confirm(hwnd)) return;

        var wasWatching = _monitor.IsRunning;
        _monitor.Stop();
        try
        {
            await Uninstaller.ExecuteAsync(restartExplorer: true);
            Environment.Exit(0);
        }
        catch (Exception ex)
        {
            Uninstaller.ShowError(hwnd, ex);
            if (wasWatching) _monitor.Start();
        }
    }

    private void ShowWindow()
    {
        DispatcherQueue.TryEnqueue(() => Activate());
    }

    [DllImport("user32.dll")]
    private static extern uint GetDpiForWindow(IntPtr hwnd);
}
