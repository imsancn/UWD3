using System.Diagnostics;
using System.Runtime.InteropServices;

namespace UWD3;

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
        Publish(StatusReport.Paused);
    }

    private void Publish(StatusReport report)
    {
        var line = $"Status {report.Kind}";
        if (report.ProcessId != 0) line += $" (Explorer PID {report.ProcessId})";
        if (!string.IsNullOrEmpty(report.Detail)) line += $": {report.Detail}";
        DiagnosticsLog.Write(line);
        StatusChanged?.Invoke(this, report);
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
        Publish(StatusReport.Watching);
        var waitingForExplorerLogged = false;
        while (!token.IsCancellationRequested)
        {
            try
            {
                var explorerPid = FindExplorerPid();
                if (explorerPid is null)
                {
                    if (!waitingForExplorerLogged)
                    {
                        waitingForExplorerLogged = true;
                        DiagnosticsLog.Write("Shell desktop (Explorer) is not available yet; waiting.");
                    }
                    // Explorer is not running yet (or is mid-restart); keep the
                    // wait short here because there is no process handle to wait on.
                    await Task.Delay(TimeSpan.FromSeconds(2), token);
                    continue;
                }
                waitingForExplorerLogged = false;

                if (explorerPid.Value != _lastExplorerPid || (_needsRetry && DateTime.UtcNow >= _retryAfterUtc))
                {
                    _lastExplorerPid = explorerPid.Value;
                    Publish(StatusReport.ExplorerRestarted(explorerPid.Value));
                    var result = await ApplyNowAsync();
                    Publish(result);
                    _needsRetry = result.Kind is not (StatusKind.Applied or StatusKind.AlreadyDisabled);
                    _retryAfterUtc = DateTime.UtcNow.AddSeconds(30);
                    if (_needsRetry)
                    {
                        await Task.Delay(TimeSpan.FromSeconds(30), token);
                        continue;
                    }
                }

                // Idle path: block on the shell Explorer process exiting instead of
                // polling GetShellWindow every 2 seconds. The 15 s timeout is only a
                // safety net in case the desktop window changes owner in-process.
                await WaitForExplorerExitAsync(explorerPid.Value, token);
            }
            catch (OperationCanceledException) { break; }
            catch (Exception ex)
            {
                Publish(StatusReport.MonitorError(ex.Message));
                try { await Task.Delay(TimeSpan.FromSeconds(5), token); }
                catch (OperationCanceledException) { break; }
            }
        }
    }

    private static async Task WaitForExplorerExitAsync(int processId, CancellationToken token)
    {
        try
        {
            using var process = Process.GetProcessById(processId);
            using var timeout = CancellationTokenSource.CreateLinkedTokenSource(token);
            timeout.CancelAfter(TimeSpan.FromSeconds(15));
            await process.WaitForExitAsync(timeout.Token);
        }
        catch (ArgumentException) { /* process already exited */ }
        catch (InvalidOperationException) { /* process already exited */ }
        catch (OperationCanceledException) when (!token.IsCancellationRequested) { /* safety re-check */ }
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
