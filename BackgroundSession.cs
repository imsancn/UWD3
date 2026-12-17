using Microsoft.UI.Dispatching;
using System.Runtime.InteropServices;

namespace UWD3;

/// <summary>
/// Lean resident host used when UWD3 starts in the background at sign-in. It runs the
/// tray icon and the Explorer monitor without creating the WinUI window or its visual tree,
/// so the idle process stays small. The window is created only when the user opens it.
/// </summary>
internal sealed class BackgroundSession : IDisposable
{
    private readonly DispatcherQueue _dispatcher;
    private readonly IntPtr _hostWindow;
    private readonly TrayHost _tray;
    private readonly ExplorerMonitor _monitor = new();
    private readonly Action _open;
    private bool _disposed;

    public BackgroundSession(Action open)
    {
        _open = open;
        _dispatcher = DispatcherQueue.GetForCurrentThread()
            ?? throw new InvalidOperationException("UI dispatcher queue is unavailable.");
        _hostWindow = CreateWindowExW(0, "STATIC", "UWD3 background host", 0, 0, 0, 0, 0,
            IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        if (_hostWindow == IntPtr.Zero)
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        try
        {
            _tray = new TrayHost(_hostWindow,
                () => _dispatcher.TryEnqueue(() => _open()),
                () => _dispatcher.TryEnqueue(UninstallFromTray),
                () => _dispatcher.TryEnqueue(Exit));
            _tray.Show();
            _monitor.Start();
        }
        catch
        {
            DestroyWindow(_hostWindow);
            throw;
        }
    }

    private async void UninstallFromTray()
    {
        if (!Uninstaller.Confirm(_hostWindow)) return;
        var wasWatching = _monitor.IsRunning;
        _monitor.Stop();
        try
        {
            await Uninstaller.ExecuteAsync(restartExplorer: true);
            Environment.Exit(0);
        }
        catch (Exception ex)
        {
            Uninstaller.ShowError(_hostWindow, ex);
            if (wasWatching) _monitor.Start();
        }
    }

    private void Exit()
    {
        Dispose();
        Environment.Exit(0);
    }

    public void Dispose()
    {
        if (_disposed) return;
        _disposed = true;
        _monitor.Dispose();
        _tray.Dispose();
        if (_hostWindow != IntPtr.Zero) DestroyWindow(_hostWindow);
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateWindowExW(uint exStyle, string className, string windowName, uint style,
        int x, int y, int width, int height, IntPtr parent, IntPtr menu, IntPtr instance, IntPtr parameter);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DestroyWindow(IntPtr hwnd);
}
