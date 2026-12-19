using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Windowing;
using System.Runtime.InteropServices;
using System.Security.Principal;
using Windows.Storage;
using Windows.UI;

namespace UWD3;

public sealed partial class MainWindow : Window
{
    private static readonly SolidColorBrush HeroNormalBrush = new(Color.FromArgb(255, 245, 244, 238));
    private static readonly SolidColorBrush HeroErrorBrush = new(Color.FromArgb(255, 228, 87, 45));

    private readonly ExplorerMonitor _monitor = new();
    private readonly WindowsSpecsInfo _windowsSpecs = WindowsSpecsReader.Read();
    private readonly TrayHost? _tray;
    private readonly string? _version;
    private StatusReport _lastStatus = StatusReport.Starting;
    private bool _loading;
    private bool _allowClose;

    public MainWindow()
    {
        InitializeComponent();
        _ = LoadHeaderIconAsync();
        _version = typeof(MainWindow).Assembly.GetName().Version?.ToString(3);
        var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "UWD3.ico");
        AppWindow.SetIcon(iconPath);
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        var dpiScale = GetDpiForWindow(hwnd) / 96.0;
        AppWindow.Resize(new Windows.Graphics.SizeInt32(
            (int)Math.Round(464 * dpiScale),
            (int)Math.Round(508 * dpiScale)));

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        ApplyTitleBarColors();

        try
        {
            _tray = new TrayHost(hwnd, ShowWindow,
                () => DispatcherQueue.TryEnqueue(UninstallFromTray),
                () => DispatcherQueue.TryEnqueue(() => { _allowClose = true; Close(); }));
            _tray.Show();
        }
        catch (Exception ex)
        {
            DiagnosticsLog.Write($"Tray host setup failed: {ex.GetType().Name}: {ex.Message}");
        }

        _loading = true;
        ApplySwitch.IsOn = true;
        PersistenceSwitch.IsOn = StartupRegistration.IsEnabled;
        ApplyLanguage();
        _loading = false;

        _monitor.StatusChanged += Monitor_StatusChanged;
        _monitor.Start();

        Closed += (_, _) => { _monitor.Dispose(); _tray?.Dispose(); };
        AppWindow.Closing += (_, e) =>
        {
            if (_allowClose) return;
            e.Cancel = true;
            AppWindow.Hide();
        };
    }

    public void HideToTray() => AppWindow.Hide();

    private void ApplyTitleBarColors()
    {
        var titleBar = AppWindow.TitleBar;
        if (titleBar is null) return;
        var transparent = Color.FromArgb(0, 0, 0, 0);
        titleBar.ButtonBackgroundColor = transparent;
        titleBar.ButtonInactiveBackgroundColor = transparent;
        titleBar.ButtonForegroundColor = Color.FromArgb(255, 245, 244, 238);
        titleBar.ButtonInactiveForegroundColor = Color.FromArgb(255, 139, 148, 159);
        titleBar.ButtonHoverBackgroundColor = Color.FromArgb(255, 31, 41, 51);
        titleBar.ButtonHoverForegroundColor = Color.FromArgb(255, 245, 244, 238);
        titleBar.ButtonPressedBackgroundColor = Color.FromArgb(255, 48, 57, 69);
        titleBar.ButtonPressedForegroundColor = Color.FromArgb(255, 245, 244, 238);
    }

    private async Task LoadHeaderIconAsync()
    {
        try
        {
            var file = await StorageFile.GetFileFromPathAsync(Path.Combine(AppContext.BaseDirectory, "Assets", "UWD3Icon.png"));
            using var stream = await file.OpenReadAsync();
            var image = new BitmapImage { DecodePixelWidth = 128 };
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
        HeaderVersionText.Text = string.IsNullOrEmpty(_version) ? string.Empty : "v" + _version;

        HeroKickerText.Text = Loc.T("ApplySwitchHeader");
        AutomationProperties.SetName(ApplySwitch, Loc.T("ApplySwitchHeader"));
        PersistenceSwitchLabel.Text = Loc.T("KeepActiveHeader");
        PersistenceHintText.Text = Loc.T("PersistenceHint");
        AutomationProperties.SetName(PersistenceSwitch, Loc.T("KeepActiveHeader"));

        SpecsTitleText.Text = Loc.T("WindowsSpecsTitle");
        SpecsExpandLabel.Text = Loc.T(SpecsPanel.Visibility == Visibility.Visible ? "CollapseDetails" : "Details");
        SpecEditionLabel.Text = Loc.T("SpecEdition");
        SpecVersionLabel.Text = Loc.T("SpecVersion");
        SpecInstalledLabel.Text = Loc.T("SpecInstalled");
        SpecEvaluationLabel.Text = Loc.T("SpecEvaluation");
        SpecOsBuildLabel.Text = Loc.T("SpecOsBuild");
        SpecExperienceLabel.Text = Loc.T("SpecExperience");
        SpecEditionValue.Text = _windowsSpecs.Edition;
        SpecVersionValue.Text = _windowsSpecs.DisplayVersion;
        SpecInstalledValue.Text = _windowsSpecs.InstallDate;
        SpecEvaluationValue.Text = _windowsSpecs.EvaluationEndDate;
        SpecOsBuildValue.Text = _windowsSpecs.OsBuild;
        SpecExperienceValue.Text = string.IsNullOrEmpty(_windowsSpecs.ExperiencePackVersion)
            ? "—"
            : Loc.F("FeatureExperiencePackName", _windowsSpecs.ExperiencePackVersion);
        SpecsSummaryText.Text = string.Join(" · ", new[]
        {
            _windowsSpecs.Edition,
            _windowsSpecs.OsBuild,
            _windowsSpecs.DisplayVersion
        }.Where(part => !string.IsNullOrWhiteSpace(part)));
        SystemText.Text = Loc.F("SystemArchitectureRole", RuntimeInformation.ProcessArchitecture,
            Loc.T(IsAdministrator() ? "RoleAdministrator" : "RoleStandardUser"));

        FooterNoteText.Text = Loc.T("FooterDisclaimer");
        CreditsText.Text = Loc.T("Credits");
        LanguageSystemItem.Content = Loc.T("LanguageSystem");
        LanguageEnglishItem.Content = Loc.T("LanguageEnglish");
        LanguageChineseItem.Content = Loc.T("LanguageChinese");
        LanguageComboBox.SelectedIndex = (int)Loc.Preference;

        RenderStatus();
    }

    private void LanguageComboBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_loading || LanguageComboBox.SelectedIndex < 0) return;
        var preference = (AppLanguage)LanguageComboBox.SelectedIndex;
        if (preference == Loc.Preference) return;
        Loc.SetPreference(preference);
        ApplyLanguage();
    }

    private void SpecsToggleButton_Click(object sender, RoutedEventArgs e)
    {
        var expand = SpecsPanel.Visibility != Visibility.Visible;
        SpecsPanel.Visibility = expand ? Visibility.Visible : Visibility.Collapsed;
        SpecsChevron.Glyph = expand ? "\uE70E" : "\uE70D";
        SpecsExpandLabel.Text = Loc.T(expand ? "CollapseDetails" : "Details");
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
        var headlineKey = _lastStatus.Kind switch
        {
            StatusKind.Starting or StatusKind.LookingForRoutine or StatusKind.Restoring or
                StatusKind.ExplorerRestarted or StatusKind.Watching => "HeroApplying",
            StatusKind.Applied or StatusKind.AlreadyDisabled => "HeroRemoved",
            StatusKind.Restored or StatusKind.AlreadyRestored or StatusKind.Paused => "HeroRestored",
            StatusKind.ExplorerNotRunning or StatusKind.ExplorerExited => "HeroWaiting",
            StatusKind.ApplyFailed or StatusKind.RestoreFailed or StatusKind.MonitorError or
                StatusKind.UnsupportedArchitecture or StatusKind.Shell32Missing or
                StatusKind.UnexpectedCodeRegion => "HeroFailed",
            _ => "HeroNotice"
        };

        HeroStatusText.Text = Loc.T(headlineKey);
        HeroStatusText.Foreground = headlineKey == "HeroFailed" ? HeroErrorBrush : HeroNormalBrush;
        HeroSummaryText.Text = _lastStatus.GetSummary();
        var detail = _lastStatus.GetDetail();
        HeroDetailText.Text = detail;
        HeroDetailText.Visibility = string.IsNullOrWhiteSpace(detail) ? Visibility.Collapsed : Visibility.Visible;
        ToolTipService.SetToolTip(HeroDetailText, string.IsNullOrWhiteSpace(detail) ? null : detail);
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
