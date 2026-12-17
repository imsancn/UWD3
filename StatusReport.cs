namespace WatermarkGuard;

internal enum StatusKind
{
    Starting,
    LookingForRoutine,
    Watching,
    Paused,
    ExplorerRestarted,
    Applied,
    AlreadyDisabled,
    ApplyFailed,
    MonitorError,
    ExplorerNotRunning,
    UnsupportedArchitecture,
    ExplorerExited,
    Shell32Missing,
    UnexpectedCodeRegion,
    Custom
}

/// <summary>Describes what ExplorerMonitor is doing so the text can be rendered in the current UI language.</summary>
internal sealed record StatusReport(StatusKind Kind, string Detail = "", int ProcessId = 0)
{
    public static StatusReport Starting => new(StatusKind.Starting);
    public static StatusReport LookingForRoutine => new(StatusKind.LookingForRoutine);
    public static StatusReport Watching => new(StatusKind.Watching);
    public static StatusReport Paused => new(StatusKind.Paused);
    public static StatusReport ExplorerNotRunning => new(StatusKind.ExplorerNotRunning);
    public static StatusReport ExplorerExited => new(StatusKind.ExplorerExited);
    public static StatusReport Shell32Missing => new(StatusKind.Shell32Missing);
    public static StatusReport UnexpectedCodeRegion => new(StatusKind.UnexpectedCodeRegion);

    public static StatusReport ExplorerRestarted(int processId) => new(StatusKind.ExplorerRestarted, ProcessId: processId);
    public static StatusReport Applied(int processId, string detail) => new(StatusKind.Applied, detail, processId);
    public static StatusReport AlreadyDisabled(int processId, string detail) => new(StatusKind.AlreadyDisabled, detail, processId);
    public static StatusReport ApplyFailed(string detail) => new(StatusKind.ApplyFailed, detail);
    public static StatusReport MonitorError(string detail) => new(StatusKind.MonitorError, detail);
    public static StatusReport UnsupportedArchitecture(string architecture) => new(StatusKind.UnsupportedArchitecture, architecture);
    public static StatusReport Custom(string message) => new(StatusKind.Custom, message);

    public string GetSummary() => Kind switch
    {
        StatusKind.Starting => Loc.T("StatusStarting"),
        StatusKind.LookingForRoutine => Loc.T("StatusLookingForRoutine"),
        StatusKind.Watching => Loc.T("StatusWatching"),
        StatusKind.Paused => Loc.T("StatusPaused"),
        StatusKind.ExplorerRestarted => Loc.F("StatusExplorerRestarted", ProcessId),
        StatusKind.Applied => Loc.T("StatusAppliedSummary"),
        StatusKind.AlreadyDisabled => Loc.T("StatusAlreadyDisabledSummary"),
        StatusKind.ApplyFailed => Loc.T("StatusApplyFailedSummary"),
        StatusKind.MonitorError => Loc.T("StatusMonitorErrorSummary"),
        StatusKind.ExplorerNotRunning => Loc.T("StatusExplorerNotRunning"),
        StatusKind.UnsupportedArchitecture => Loc.F("StatusUnsupportedArchitecture", Detail),
        StatusKind.ExplorerExited => Loc.T("StatusExplorerExited"),
        StatusKind.Shell32Missing => Loc.T("StatusShell32Missing"),
        StatusKind.UnexpectedCodeRegion => Loc.T("StatusUnexpectedCodeRegion"),
        StatusKind.Custom => Detail,
        _ => Detail
    };

    public string GetDetail() => Kind switch
    {
        StatusKind.Applied or StatusKind.AlreadyDisabled or StatusKind.ApplyFailed or StatusKind.MonitorError => Detail,
        _ => string.Empty
    };
}
