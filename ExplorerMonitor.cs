using System.Diagnostics;
using System.Runtime.InteropServices;

namespace WatermarkGuard;

internal sealed class ExplorerMonitor : IDisposable
{
    private CancellationTokenSource? _cancellation;
    private int _lastExplorerPid;
    private DateTime _retryAfterUtc;
    private bool _needsRetry;
    private readonly SemaphoreSlim _applyLock = new(1, 1);

    public event EventHandler<StatusReport>? StatusChanged;

    public bool IsRunning => _cancellation is { IsCancellationRequested: false };

    public void Start()
    {
        if (_cancellation is { IsCancellationRequested: false }) return;
        _lastExplorerPid = 0;
        _needsRetry = false;
        _retryAfterUtc = DateTime.MinValue;
        _cancellation = new CancellationTokenSource();
        _ = MonitorAsync(_cancellation.Token);
    }

    public void Stop()
    {
        _cancellation?.Cancel();
        _cancellation?.Dispose();
        _cancellation = null;
        StatusChanged?.Invoke(this, StatusReport.Paused);
    }

    public async Task<StatusReport> ApplyNowAsync()
    {
        await _applyLock.WaitAsync();
        try
        {
            var explorerPid = FindExplorerPid();
            if (explorerPid is null) return StatusReport.ExplorerNotRunning;
            return await Task.Run(() => WatermarkPatcher.Apply(explorerPid.Value));
        }
        catch (Exception ex)
        {
            return StatusReport.ApplyFailed(ex.Message);
        }
        finally { _applyLock.Release(); }
    }

    public async Task<StatusReport> RestoreAsync()
    {
        await _applyLock.WaitAsync();
        try
        {
            var explorerPid = FindExplorerPid();
            if (explorerPid is null) return StatusReport.ExplorerNotRunning;
            return await Task.Run(() => WatermarkPatcher.Restore(explorerPid.Value));
        }
        catch (Exception ex)
        {
            return StatusReport.RestoreFailed(ex.Message);
        }
        finally { _applyLock.Release(); }
    }

    private async Task MonitorAsync(CancellationToken token)
    {
        StatusChanged?.Invoke(this, StatusReport.Watching);
        while (!token.IsCancellationRequested)
        {
            try
            {
                var explorerPid = FindExplorerPid();
                if (explorerPid is not null && (explorerPid.Value != _lastExplorerPid || (_needsRetry && DateTime.UtcNow >= _retryAfterUtc)))
                {
                    _lastExplorerPid = explorerPid.Value;
                    StatusChanged?.Invoke(this, StatusReport.ExplorerRestarted(explorerPid.Value));
                    var result = await ApplyNowAsync();
                    StatusChanged?.Invoke(this, result);
                    _needsRetry = result.Kind is not (StatusKind.Applied or StatusKind.AlreadyDisabled);
                    _retryAfterUtc = DateTime.UtcNow.AddSeconds(30);
                }
            }
            catch (Exception ex)
            {
                StatusChanged?.Invoke(this, StatusReport.MonitorError(ex.Message));
            }
            try { await Task.Delay(TimeSpan.FromSeconds(2), token); }
            catch (OperationCanceledException) { break; }
        }
    }

    private static int? FindExplorerPid()
    {
        // Explorer can run file-window processes separately from the desktop
        // shell. The shell window's owner is the process that paints the
        // desktop watermark; selecting the first explorer.exe can patch an
        // unrelated File Explorer process and leave the desktop unchanged.
        var shellWindow = GetShellWindow();
        if (shellWindow == IntPtr.Zero) return null;

        _ = GetWindowThreadProcessId(shellWindow, out var processId);
        if (processId == 0 || processId > int.MaxValue) return null;

        try
        {
            using var process = Process.GetProcessById((int)processId);
            var expectedPath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe");
            return string.Equals(process.MainModule?.FileName, expectedPath, StringComparison.OrdinalIgnoreCase)
                ? process.Id
                : null;
        }
        catch (ArgumentException) { return null; }
        catch (InvalidOperationException) { return null; }
        catch (System.ComponentModel.Win32Exception) { return null; }
    }

    [DllImport("user32.dll")]
    private static extern IntPtr GetShellWindow();

    [DllImport("user32.dll", SetLastError = true)]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);

    public void Dispose()
    {
        Stop();
        _applyLock.Dispose();
    }
}
