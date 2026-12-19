using System.Runtime.InteropServices;

namespace UWD3;

/// <summary>Small native notification-area icon; avoids mixing WinForms with WinUI XAML.</summary>
internal sealed class TrayHost : IDisposable
{
    private const uint WmApp = 0x8000;
    private const uint WmTimer = 0x0113;
    private const uint WmLButtonUp = 0x0202;
    private const uint WmLButtonDoubleClick = 0x0203;
    private const uint WmRButtonUp = 0x0205;
    private const uint NimAdd = 0;
    private const uint NimDelete = 2;
    private const uint NifMessage = 1;
    private const uint NifIcon = 2;
    private const uint NifTip = 4;
    private const uint MfString = 0;
    private const uint MfSeparator = 0x800;
    private const uint TpmRightButton = 2;
    private const uint TpmReturnCommand = 0x0100;
    private const nuint RetryTimerId = 0x5557;
    private const uint RetryMilliseconds = 2000;
    private const int GwlpWndProc = -4;
    private const uint IdOpen = 1001;
    private const uint IdExit = 1002;
    private const uint IdUninstall = 1003;
    private const uint ImageIcon = 1;
    private const uint LoadFromFile = 0x0010;

    private readonly IntPtr _window;
    private readonly Action _showWindow;
    private readonly Action _uninstall;
    private readonly Action _exit;
    private readonly uint _callbackMessage = WmApp + 17;
    private readonly WindowProcedure _windowProcedure;
    private readonly IntPtr _originalWindowProcedure;
    private readonly IntPtr _icon;
    private readonly uint _taskbarCreatedMessage;
    private bool _added;
    private bool _retryTimerActive;
    private bool _failureLogged;

    public TrayHost(IntPtr window, Action showWindow, Action uninstall, Action exit)
    {
        _window = window;
        _showWindow = showWindow;
        _uninstall = uninstall;
        _exit = exit;
        _taskbarCreatedMessage = RegisterWindowMessageW("TaskbarCreated");
        var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "UWD3.ico");
        _icon = LoadImageW(IntPtr.Zero, iconPath, ImageIcon, 32, 32, LoadFromFile);
        if (_icon == IntPtr.Zero)
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("TrayIconLoadFailed"));
        _windowProcedure = WindowProc;
        _originalWindowProcedure = SetWindowLongPtr(_window, GwlpWndProc, Marshal.GetFunctionPointerForDelegate(_windowProcedure));
        if (_originalWindowProcedure == IntPtr.Zero)
        {
            DestroyIcon(_icon);
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(), Loc.T("TrayCallbackRegisterFailed"));
        }
    }

    /// <summary>True once the notification-area icon is registered.</summary>
    public bool IsShown => _added;

    /// <summary>
    /// Adds the notification-area icon. During sign-in starts the taskbar can still be
    /// initializing, so a failure here is retried on a timer and on TaskbarCreated
    /// instead of aborting the caller.
    /// </summary>
    public bool Show() => TryAdd();

    private bool TryAdd()
    {
        if (_added) return true;
        var data = CreateData();
        _added = Shell_NotifyIconW(NimAdd, ref data);
        if (_added)
        {
            if (_retryTimerActive)
            {
                KillTimer(_window, RetryTimerId);
                _retryTimerActive = false;
            }
            if (_failureLogged) DiagnosticsLog.Write("Tray icon added after retry.");
            _failureLogged = false;
            return true;
        }

        var error = Marshal.GetLastWin32Error();
        if (!_retryTimerActive)
            _retryTimerActive = SetTimer(_window, RetryTimerId, RetryMilliseconds, IntPtr.Zero) != 0;
        if (!_failureLogged)
        {
            _failureLogged = true;
            DiagnosticsLog.Write($"Tray icon add failed (Win32 {error}); retrying={_retryTimerActive}.");
        }
        return false;
    }

    private NotifyIconData CreateData() => new()
    {
        Size = (uint)Marshal.SizeOf<NotifyIconData>(),
        Window = _window,
        Id = 1,
        Flags = NifMessage | NifIcon | NifTip,
        CallbackMessage = _callbackMessage,
        Icon = _icon,
        Tip = Loc.T("AppName"),
        Info = string.Empty,
        InfoTitle = string.Empty
    };

    private IntPtr WindowProc(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam)
    {
        if (hwnd == _window)
        {
            if (_taskbarCreatedMessage != 0 && message == _taskbarCreatedMessage)
            {
                // Explorer (re)created the taskbar: register the icon again.
                _added = false;
                _ = TryAdd();
                return IntPtr.Zero;
            }
            if (message == WmTimer && wParam == (IntPtr)(nint)RetryTimerId)
            {
                _ = TryAdd();
                return IntPtr.Zero;
            }
            if (message == _callbackMessage)
            {
                var notification = unchecked((uint)lParam.ToInt64());
                if (notification is WmLButtonUp or WmLButtonDoubleClick) _showWindow();
                else if (notification == WmRButtonUp) ShowMenu();
                return IntPtr.Zero;
            }
        }
        return CallWindowProc(_originalWindowProcedure, hwnd, message, wParam, lParam);
    }

    private void ShowMenu()
    {
        var menu = CreatePopupMenu();
        if (menu == IntPtr.Zero) return;
        try
        {
            AppendMenuW(menu, MfString, IdOpen, Loc.T("TrayOpen"));
            AppendMenuW(menu, MfString, IdUninstall, Loc.T("TrayUninstall"));
            AppendMenuW(menu, MfSeparator, 0, null);
            AppendMenuW(menu, MfString, IdExit, Loc.T("TrayExit"));
            GetCursorPos(out var point);
            SetForegroundWindow(_window);
            var command = TrackPopupMenu(menu, TpmRightButton | TpmReturnCommand, point.X, point.Y, 0, _window, IntPtr.Zero);
            if (command == IdOpen) _showWindow();
            else if (command == IdUninstall) _uninstall();
            else if (command == IdExit) _exit();
            PostMessageW(_window, 0, IntPtr.Zero, IntPtr.Zero);
        }
        finally { DestroyMenu(menu); }
    }

    public void Dispose()
    {
        if (_retryTimerActive)
        {
            KillTimer(_window, RetryTimerId);
            _retryTimerActive = false;
        }
        if (_added)
        {
            var data = CreateData();
            Shell_NotifyIconW(NimDelete, ref data);
            _added = false;
        }
        if (_originalWindowProcedure != IntPtr.Zero)
            SetWindowLongPtr(_window, GwlpWndProc, _originalWindowProcedure);
        if (_icon != IntPtr.Zero) DestroyIcon(_icon);
        GC.KeepAlive(_windowProcedure);
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct NotifyIconData
    {
        public uint Size;
        public IntPtr Window;
        public uint Id;
        public uint Flags;
        public uint CallbackMessage;
        public IntPtr Icon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Tip;
        public uint State;
        public uint StateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Info;
        public uint TimeoutOrVersion;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string InfoTitle;
        public uint InfoFlags;
        public Guid ItemGuid;
        public IntPtr BalloonIcon;
    }

    [StructLayout(LayoutKind.Sequential)] private struct Point { public int X; public int Y; }
    [UnmanagedFunctionPointer(CallingConvention.Winapi)] private delegate IntPtr WindowProcedure(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool Shell_NotifyIconW(uint message, ref NotifyIconData data);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] private static extern uint RegisterWindowMessageW(string name);
    [DllImport("user32.dll", SetLastError = true)] private static extern nuint SetTimer(IntPtr hwnd, nuint idEvent, uint elapse, IntPtr timerProc);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool KillTimer(IntPtr hwnd, nuint idEvent);
    [DllImport("user32.dll", EntryPoint = "SetWindowLongPtrW", SetLastError = true)] private static extern IntPtr SetWindowLongPtr(IntPtr hwnd, int index, IntPtr newValue);
    [DllImport("user32.dll")] private static extern IntPtr CallWindowProc(IntPtr previous, IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] private static extern IntPtr LoadImageW(IntPtr instance, string name, uint type, int width, int height, uint loadFlags);
    [DllImport("user32.dll", SetLastError = true)] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool DestroyIcon(IntPtr icon);
    [DllImport("user32.dll")] private static extern IntPtr CreatePopupMenu();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool AppendMenuW(IntPtr menu, uint flags, uint item, string? text);
    [DllImport("user32.dll")] private static extern uint TrackPopupMenu(IntPtr menu, uint flags, int x, int y, int reserved, IntPtr hwnd, IntPtr rect);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool DestroyMenu(IntPtr menu);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool GetCursorPos(out Point point);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] [return: MarshalAs(UnmanagedType.Bool)] private static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);
}
