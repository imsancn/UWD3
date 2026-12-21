use std::ffi::c_void;
use std::ptr;

use uwd_core::i18n as loc;
use uwd_core::specs::{self, WindowsSpecsInfo};
use uwd_core::startup;
use uwd_core::status::StatusReport;
use uwd_core::{diagnostics, pe, MonitorCommand, MonitorHandle};

use windows_sys::Win32::Foundation::{
    COLORREF, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetTextExtentPoint32W, InvalidateRect, LineTo, MoveToEx, PAINTSTRUCT, ReleaseDC, RoundRect,
    ScreenToClient, SelectObject, SetBkMode, SetTextColor, UpdateWindow, DT_CALCRECT, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_TOP, DT_VCENTER, DT_WORDBREAK, HDC,
    HFONT, HGDIOBJ, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONDATAW_0,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, DrawIconEx, GetClientRect, GetCursorPos, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IsIconic, KillTimer, LoadCursorW,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TrackPopupMenu,
    TranslateMessage, CREATESTRUCTW, DI_NORMAL, GWLP_USERDATA, HTBOTTOM, HTBOTTOMLEFT,
    ICON_BIG, ICON_SMALL, WM_SETICON,
    HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOW, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
    WNDCLASSEXW, WM_APP, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCALCSIZE, WM_NCCREATE,
    WM_NCHITTEST, WM_NULL, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WS_EX_APPWINDOW,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};
use crate::assets;

const WM_TRAY_CALLBACK: u32 = WM_APP + 17;
const WM_MOUSELEAVE: u32 = 675;
const TIMER_MONITOR: usize = 1;
const TIMER_TRAY_RETRY: usize = 0x5557;
const TRAY_ID: u32 = 1;
const LANG_EN: u8 = 1;
const LANG_ZH: u8 = 2;
const BASE_HEIGHT_DIP: f64 = 508.0;
const EXPANDED_EXTRA_DIP: f64 = 172.0;
const WINDOW_WIDTH_DIP: f64 = 464.0;

// Palette from the 1.x design.
const C_INK: COLORREF = 0x16110D; // #0D1116 -> BGR
const C_PAPER: COLORREF = 0xEAEFEF; // #EFEFEA
const C_CARD: COLORREF = 0xEEF4F5; // #F5F4EE
const C_LINE: COLORREF = 0xCED4D3; // #D3D4CE
const C_MUTED: COLORREF = 0x6D6661; // #61666D
const C_DIM: COLORREF = 0x9F948B; // #8B949F
const C_SIGNAL: COLORREF = 0x2D57E4; // #E4572D
const C_SIGNAL_HOVER: COLORREF = 0x426AF0;
const C_WHITE: COLORREF = 0xEEF4F5; // #F5F4EE
const C_SOFT: COLORREF = 0xD5CEC9; // #C9CED5
const C_TEXT_DARK: COLORREF = 0x453930; // #303945
const C_HOVER_DARK: COLORREF = 0x33291F; // #1F2933
const C_HOVER_LIGHT: COLORREF = 0xE2E8E8; // #E8E8E2
const C_OFF_PILL: COLORREF = 0x4E4640; // #40464E-ish
const C_OFF_PILL_LIGHT: COLORREF = 0xCED4D3;
const C_LINK: COLORREF = 0x264AC7; // #C74A26, readable orange-ink for footer links

struct CreditToken {
    text: &'static str,
    url: Option<&'static str>,
}

const CREDIT_ZH: [CreditToken; 8] = [
    CreditToken { text: "UWD3 作者 ", url: None },
    CreditToken { text: "@imsancn", url: Some("https://github.com/imsancn") },
    CreditToken { text: " · Code by 大肥鱼（DeepSeek） · 基于 ", url: None },
    CreditToken { text: "XZDDev 开源 WatermarkGuard 代码", url: Some("https://github.com/XZDDev/WatermarkGuard") },
    CreditToken { text: " · 灵感来自 ", url: None },
    CreditToken { text: "pr701 的 UWD", url: Some("https://github.com/pr701/universal-watermark-disabler") },
    CreditToken { text: " 与 ", url: None },
    CreditToken { text: "@machineonamission 的 UWD2", url: Some("https://github.com/machineonamission/uwd2") },
];

const CREDIT_EN: [CreditToken; 8] = [
    CreditToken { text: "UWD3 by ", url: None },
    CreditToken { text: "@imsancn", url: Some("https://github.com/imsancn") },
    CreditToken { text: " · Code by 大肥鱼 (DeepSeek) · Based on ", url: None },
    CreditToken { text: "XZDDev's open-source WatermarkGuard code", url: Some("https://github.com/XZDDev/WatermarkGuard") },
    CreditToken { text: " · Inspired by ", url: None },
    CreditToken { text: "UWD by pr701", url: Some("https://github.com/pr701/universal-watermark-disabler") },
    CreditToken { text: " and ", url: None },
    CreditToken { text: "UWD2 by @machineonamission", url: Some("https://github.com/machineonamission/uwd2") },
];

fn credit_tokens() -> &'static [CreditToken] {
    if loc::is_chinese() { &CREDIT_ZH } else { &CREDIT_EN }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hot {
    None,
    ApplyToggle,
    StartupToggle,
    SpecsRow,
    Language,
    Minimize,
    Close,
    Link(usize),
}

struct Fonts {
    word: HFONT,
    mono_small: HFONT,
    mono_11: HFONT,
    hero: HFONT,
    body: HFONT,
    small: HFONT,
    smaller: HFONT,
    footer: HFONT,
    spec: HFONT,
}

impl Fonts {
    fn create(scale: f32) -> Self {
        let px = |v: f32| -((v * scale).round().max(1.0) as i32);
        let make = |size: f32, weight: i32, face: &str| -> HFONT {
            let face_w: Vec<u16> = face.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                CreateFontW(
                    px(size),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    1, // DEFAULT_CHARSET
                    0,
                    0,
                    5, // CLEARTYPE_QUALITY
                    0,
                    face_w.as_ptr(),
                )
            }
        };
        Self {
            word: make(23.0, 900, "Segoe UI"),
            mono_small: make(9.5, 500, "Consolas"),
            mono_11: make(11.0, 400, "Consolas"),
            hero: make(31.0, 700, "Segoe UI"),
            body: make(14.0, 400, "Segoe UI"),
            small: make(12.0, 400, "Segoe UI"),
            smaller: make(11.0, 400, "Segoe UI"),
            footer: make(10.0, 400, "Segoe UI"),
            spec: make(12.0, 400, "Segoe UI"),
        }
    }

    fn destroy(&self) {
        unsafe {
            for f in [
                self.word,
                self.mono_small,
                self.mono_11,
                self.hero,
                self.body,
                self.small,
                self.smaller,
                self.footer,
                self.spec,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Layout {
    w: i32,
    h: i32,
    s: f32,
    header_h: i32,
    hero: RECT,
    hero_toggle: RECT,
    settings: RECT,
    startup_toggle: RECT,
    specs_row: RECT,
    specs_panel: RECT,
    close_btn: RECT,
    min_btn: RECT,
    footer_top: i32,
    lang_btn: RECT,
}

impl Layout {
    fn new(w: i32, h: i32, scale: f32, expanded: bool) -> Self {
        let s = |v: f64| -> i32 { (v * scale as f64).round() as i32 };
        let header_h = s(72.0);
        let hero = RECT {
            left: s(20.0),
            top: header_h + s(16.0),
            right: w - s(20.0),
            bottom: header_h + s(16.0) + s(138.0),
        };
        let toggle_w = s(68.0);
        let toggle_h = s(38.0);
        let hero_toggle = RECT {
            left: hero.right - s(18.0) - toggle_w,
            top: (hero.top + hero.bottom - toggle_h) / 2,
            right: hero.right - s(18.0),
            bottom: (hero.top + hero.bottom - toggle_h) / 2 + toggle_h,
        };
        let settings_top = hero.bottom + s(12.0);
        let startup_row_h = s(64.0);
        let specs_row_h = s(56.0);
        let panel_h = if expanded { s(146.0) } else { 0 };
        let settings_h = startup_row_h + specs_row_h + panel_h + s(7.0);
        let settings = RECT {
            left: s(20.0),
            top: settings_top,
            right: w - s(20.0),
            bottom: settings_top + settings_h,
        };
        let st_w = s(52.0);
        let st_h = s(29.0);
        let startup_toggle = RECT {
            left: settings.right - s(16.0) - st_w,
            top: settings.top + (startup_row_h - st_h) / 2,
            right: settings.right - s(16.0),
            bottom: settings.top + (startup_row_h - st_h) / 2 + st_h,
        };
        let specs_row = RECT {
            left: settings.left,
            top: settings.top + startup_row_h,
            right: settings.right,
            bottom: settings.top + startup_row_h + specs_row_h,
        };
        let specs_panel = RECT {
            left: settings.left + s(16.0),
            top: specs_row.bottom,
            right: settings.right - s(16.0),
            bottom: specs_row.bottom + panel_h,
        };
        let close_btn = RECT {
            left: w - s(46.0),
            top: 0,
            right: w,
            bottom: header_h,
        };
        let min_btn = RECT {
            left: w - s(92.0),
            top: 0,
            right: w - s(46.0),
            bottom: header_h,
        };
        let footer_top = h - s(128.0);
        let lang_btn = RECT {
            left: w - s(20.0) - s(112.0),
            top: footer_top + s(12.0),
            right: w - s(20.0),
            bottom: footer_top + s(42.0),
        };
        Self {
            w,
            h,
            s: scale,
            header_h,
            hero,
            hero_toggle,
            settings,
            startup_toggle,
            specs_row,
            specs_panel,
            close_btn,
            min_btn,
            footer_top,
            lang_btn,
        }
    }

    fn hit(&self, x: i32, y: i32) -> Hot {
        if in_rect(&self.close_btn, x, y) {
            return Hot::Close;
        }
        if in_rect(&self.min_btn, x, y) {
            return Hot::Minimize;
        }
        if in_rect(&self.hero_toggle, x, y) {
            return Hot::ApplyToggle;
        }
        if in_rect(&self.startup_toggle, x, y) {
            return Hot::StartupToggle;
        }
        if in_rect(&self.specs_row, x, y) {
            return Hot::SpecsRow;
        }
        if in_rect(&self.lang_btn, x, y) {
            return Hot::Language;
        }
        Hot::None
    }
}

fn in_rect(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

struct AppState {
    hwnd: HWND,
    scale: f32,
    fonts: Option<Fonts>,
    header_icon: *mut c_void,
    window_small_icon: *mut c_void,
    tray_icon: *mut c_void,
    tray_added: bool,
    tray_retry_active: bool,
    tray_failure_logged: bool,
    taskbar_created_msg: u32,
    monitor: Option<MonitorHandle>,
    status: StatusReport,
    apply_enabled: bool,
    startup_enabled: bool,
    specs: Option<WindowsSpecsInfo>,
    specs_expanded: bool,
    hover: Hot,
    pressing: Hot,
    link_rects: Vec<(RECT, &'static str)>,
    mouse_tracking: bool,
    window_visible: bool,
    exiting: bool,
}

impl AppState {
    fn new(background: bool) -> Self {
        Self {
            hwnd: ptr::null_mut(),
            scale: 1.0,
            fonts: None,
            header_icon: ptr::null_mut(),
            window_small_icon: ptr::null_mut(),
            tray_icon: ptr::null_mut(),
            tray_added: false,
            tray_retry_active: false,
            tray_failure_logged: false,
            taskbar_created_msg: 0,
            monitor: None,
            status: StatusReport::starting(),
            apply_enabled: true,
            startup_enabled: false,
            specs: None,
            specs_expanded: false,
            hover: Hot::None,
            pressing: Hot::None,
            link_rects: Vec::new(),
            mouse_tracking: false,
            window_visible: !background,
            exiting: false,
        }
    }

    fn rebuild_fonts(&mut self) {
        if let Some(old) = self.fonts.take() {
            old.destroy();
        }
        self.fonts = Some(Fonts::create(self.scale));
    }

    fn layout(&self, w: i32, h: i32) -> Layout {
        Layout::new(w, h, self.scale, self.specs_expanded)
    }

    fn client_layout(&self) -> Layout {
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        self.layout(rect.right - rect.left, rect.bottom - rect.top)
    }

    fn desired_height_dip(&self) -> f64 {
        if self.specs_expanded {
            BASE_HEIGHT_DIP + EXPANDED_EXTRA_DIP
        } else {
            BASE_HEIGHT_DIP
        }
    }

    fn resize_for_content(&self) {
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetWindowRect(self.hwnd, &mut rect);
        }
        let w = (WINDOW_WIDTH_DIP * self.scale as f64).round() as i32;
        let h = (self.desired_height_dip() * self.scale as f64).round() as i32;
        unsafe {
            SetWindowPos(
                self.hwnd,
                ptr::null_mut(),
                rect.left,
                rect.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let mut client: RECT = std::mem::zeroed();
            GetClientRect(self.hwnd, &mut client);
            let _ = client;
            InvalidateRect(self.hwnd, ptr::null(), 1);
        }
    }

    fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, ptr::null(), 0);
        }
    }

    fn set_window_title(&self) {
        let title: Vec<u16> = loc::t("AppName")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            SetWindowTextW(self.hwnd, title.as_ptr());
        }
    }

    /// Lazily creates GDI fonts, window icons and Windows specs the first time the
    /// window is shown. Background sign-in starts skip all of this work.
    fn ensure_window_ui(&mut self) {
        let first_show = self.specs.is_none();
        if self.fonts.is_none() {
            self.rebuild_fonts();
        }
        if self.header_icon.is_null() {
            self.header_icon = assets::load_icon(48);
            if !self.header_icon.is_null() {
                unsafe {
                    SendMessageW(self.hwnd, WM_SETICON, ICON_BIG as WPARAM, self.header_icon as LPARAM);
                }
            }
        }
        if self.window_small_icon.is_null() {
            self.window_small_icon = assets::load_icon(16);
            if !self.window_small_icon.is_null() {
                unsafe {
                    SendMessageW(
                        self.hwnd,
                        WM_SETICON,
                        ICON_SMALL as WPARAM,
                        self.window_small_icon as LPARAM,
                    );
                }
            }
        }
        if self.specs.is_none() {
            self.specs = Some(specs::read());
        }
        if first_show {
            // Querying the logon task via COM is only needed when the window
            // is actually shown; background sign-in starts skip it.
            self.startup_enabled = startup::is_enabled();
            diagnostics::timing("window UI ready");
        }
        self.set_window_title();
    }

    fn show_window(&mut self) {
        self.ensure_window_ui();
        let cmd = if unsafe { IsIconic(self.hwnd) } != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        unsafe {
            ShowWindow(self.hwnd, cmd);
            SetForegroundWindow(self.hwnd);
        }
        self.window_visible = true;
        self.invalidate();
    }

    fn hide_to_tray(&mut self) {
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.window_visible = false;
    }

    fn init(&mut self, hwnd: HWND) {
        self.hwnd = hwnd;
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        self.scale = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
        self.tray_icon = assets::load_icon(32);
        self.taskbar_created_msg = {
            let name: Vec<u16> = "TaskbarCreated"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe { RegisterWindowMessageW(name.as_ptr()) }
        };
        self.monitor = Some(MonitorHandle::spawn());
        unsafe {
            SetTimer(hwnd, TIMER_MONITOR, 150, None);
        }
        self.tray_add();
        diagnostics::timing("resident init");
    }

    fn notify_data(&self, flags: u32) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.hwnd;
        data.uID = TRAY_ID;
        data.uFlags = flags;
        data.uCallbackMessage = WM_TRAY_CALLBACK;
        data.hIcon = self.tray_icon;
        data.Anonymous = NOTIFYICONDATAW_0 { uVersion: 0 };
        let tip = loc::t("AppName").encode_utf16();
        for (i, ch) in tip.take(127).enumerate() {
            data.szTip[i] = ch;
        }
        data
    }

    fn tray_add(&mut self) {
        if self.tray_added {
            return;
        }
        let data = self.notify_data(NIF_MESSAGE | NIF_ICON | NIF_TIP);
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0;
        if ok {
            self.tray_added = true;
            if self.tray_retry_active {
                unsafe {
                    KillTimer(self.hwnd, TIMER_TRAY_RETRY);
                }
                self.tray_retry_active = false;
            }
            if self.tray_failure_logged {
                diagnostics::write("Tray icon added after retry.");
            }
            self.tray_failure_logged = false;
        } else {
            let err = unsafe { GetLastError() };
            if !self.tray_retry_active {
                let timer = unsafe { SetTimer(self.hwnd, TIMER_TRAY_RETRY, 2000, None) };
                self.tray_retry_active = timer != 0;
            }
            if !self.tray_failure_logged {
                self.tray_failure_logged = true;
                diagnostics::write(&format!(
                    "Tray icon add failed (Win32 {err}); retrying={}.",
                    self.tray_retry_active
                ));
            }
        }
    }

    fn tray_remove(&mut self) {
        if self.tray_added {
            let data = self.notify_data(0);
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &data);
            }
            self.tray_added = false;
        }
        if self.tray_retry_active {
            unsafe {
                KillTimer(self.hwnd, TIMER_TRAY_RETRY);
            }
            self.tray_retry_active = false;
        }
    }

    fn tray_update_tip(&mut self) {
        if self.tray_added {
            let data = self.notify_data(NIF_TIP);
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &data);
            }
        }
    }

    fn show_tray_menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let open: Vec<u16> = loc::t("TrayOpen").encode_utf16().chain(std::iter::once(0)).collect();
            let exit: Vec<u16> = loc::t("TrayExit").encode_utf16().chain(std::iter::once(0)).collect();
            AppendMenuW(menu, MF_STRING, 1001, open.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuW(menu, MF_STRING, 1002, exit.as_ptr());
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                ptr::null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            match cmd {
                1001 => self.show_window(),
                1002 => {
                    self.exiting = true;
                    DestroyWindow(self.hwnd);
                }
                _ => {}
            }
        }
    }

    fn show_language_menu(&mut self, layout: &Layout) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let pref = loc::preference();
            let items = [
                (2000u32, 0u8, "LanguageSystem"),
                (2001, LANG_EN, "LanguageEnglish"),
                (2002, LANG_ZH, "LanguageChinese"),
            ];
            for (id, value, key) in items {
                let text: Vec<u16> = loc::t(key).encode_utf16().chain(std::iter::once(0)).collect();
                let mut flags = MF_STRING;
                if pref == value {
                    flags |= MF_CHECKED;
                }
                AppendMenuW(menu, flags, id as usize, text.as_ptr());
            }
            let mut pt = POINT {
                x: layout.lang_btn.left,
                y: layout.lang_btn.bottom,
            };
            ClientToScreen(self.hwnd, &mut pt);
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                ptr::null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            let new_pref = match cmd {
                2000 => Some(0u8),
                2001 => Some(LANG_EN),
                2002 => Some(LANG_ZH),
                _ => None,
            };
            if let Some(p) = new_pref {
                if p != pref {
                    startup::save_language_preference(p);
                    self.set_window_title();
                    self.tray_update_tip();
                    self.invalidate();
                }
            }
        }
    }

    fn hit_test(&self, x: i32, y: i32, layout: &Layout) -> Hot {
        let hot = layout.hit(x, y);
        if hot != Hot::None {
            return hot;
        }
        for (index, (rect, _)) in self.link_rects.iter().enumerate() {
            if in_rect(rect, x, y) {
                return Hot::Link(index);
            }
        }
        Hot::None
    }

    fn activate(&mut self, hot: Hot, layout: &Layout) {
        match hot {
            Hot::Close => self.hide_to_tray(),
            Hot::Minimize => unsafe {
                ShowWindow(self.hwnd, SW_MINIMIZE);
            },
            Hot::ApplyToggle => {
                self.apply_enabled = !self.apply_enabled;
                if let Some(monitor) = &self.monitor {
                    monitor.send(if self.apply_enabled {
                        MonitorCommand::Enable
                    } else {
                        MonitorCommand::Disable
                    });
                }
                self.invalidate();
            }
            Hot::StartupToggle => {
                let target = !self.startup_enabled;
                match startup::set_enabled(target) {
                    Ok(()) => self.startup_enabled = target,
                    Err(err) => {
                        self.startup_enabled = startup::is_enabled();
                        self.status =
                            StatusReport::custom(loc::tf("StatusSignInSettingFailed", &[&err]));
                    }
                }
                self.invalidate();
            }
            Hot::SpecsRow => {
                self.specs_expanded = !self.specs_expanded;
                self.hover = Hot::None;
                self.resize_for_content();
            }
            Hot::Language => self.show_language_menu(layout),
            Hot::Link(index) => {
                if let Some((_, url)) = self.link_rects.get(index) {
                    open_url(url);
                }
            }
            Hot::None => {}
        }
    }

    fn drain_monitor_events(&mut self) {
        let mut received = Vec::new();
        if let Some(monitor) = &self.monitor {
            while let Some(event) = monitor.try_recv() {
                received.push(event);
            }
        }
        if received.is_empty() {
            return;
        }
        for event in received {
            self.status = event.report;
            self.apply_enabled = event.enabled;
        }
        self.invalidate();
    }

    fn language_label(pref: u8) -> &'static str {
        match pref {
            1 => loc::t("LanguageEnglish"),
            2 => loc::t("LanguageChinese"),
            _ => loc::t("LanguageSystem"),
        }
    }

    fn paint(&mut self, hwnd: HWND) {
        if self.fonts.is_none() || self.specs.is_none() {
            self.ensure_window_ui();
        }
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w.max(1), h.max(1));
            let old_bmp = SelectObject(mem, bmp as HGDIOBJ);
            SetBkMode(mem, TRANSPARENT as i32);
            fill_rect(mem, &RECT { left: 0, top: 0, right: w, bottom: h }, C_PAPER);
            let Some(fonts) = &self.fonts else {
                BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
                SelectObject(mem, old_bmp);
                DeleteObject(bmp as HGDIOBJ);
                DeleteDC(mem);
                EndPaint(hwnd, &ps);
                return;
            };
            let layout = self.layout(w, h);
            self.draw_header(mem, fonts, &layout);
            self.draw_hero(mem, fonts, &layout);
            self.draw_settings(mem, fonts, &layout);
            let links = self.draw_footer(mem, fonts, &layout);
            self.link_rects = links;
            BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp as HGDIOBJ);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
        }
    }

    unsafe fn draw_header(&self, hdc: HDC, fonts: &Fonts, l: &Layout) {
        fill_rect(hdc, &RECT { left: 0, top: 0, right: l.w, bottom: l.header_h }, C_INK);
        let pad = (20.0 * l.s).round() as i32;
        let icon_size = (36.0 * l.s).round() as i32;
        let icon_y = (l.header_h - icon_size) / 2 + (1.0 * l.s).round() as i32;
        if !self.header_icon.is_null() {
            DrawIconEx(
                hdc,
                pad,
                icon_y,
                self.header_icon,
                icon_size,
                icon_size,
                0,
                ptr::null_mut(),
                DI_NORMAL,
            );
        }
        let text_x = pad + icon_size + (12.0 * l.s).round() as i32;
        let word_y = (11.0 * l.s).round() as i32;
        let word_font = fonts.word;
        let uwd_w = text_width(hdc, "UWD", word_font);
        draw_text(hdc, "UWD", text_x, word_y, word_font, C_WHITE, 0);
        draw_text(hdc, "3", text_x + uwd_w, word_y, word_font, C_SIGNAL, 0);
        let three_w = text_width(hdc, "3", word_font);
        let version = format!("v{}", uwd_core::VERSION);
        draw_text(
            hdc,
            &version,
            text_x + uwd_w + three_w + (10.0 * l.s).round() as i32,
            word_y + (10.0 * l.s).round() as i32,
            fonts.mono_11,
            C_DIM,
            0,
        );
        draw_text(
            hdc,
            "UNIVERSAL WATERMARK DISABLER 3",
            text_x,
            word_y + (27.0 * l.s).round() as i32,
            fonts.mono_small,
            C_DIM,
            0,
        );

        // Custom caption buttons.
        for (rect, hot) in [
            (&l.min_btn, Hot::Minimize),
            (&l.close_btn, Hot::Close),
        ] {
            let hovered = self.hover == hot;
            if hovered {
                fill_rect(hdc, rect, if hot == Hot::Close { C_SIGNAL } else { C_HOVER_DARK });
            }
            let cx = (rect.left + rect.right) / 2;
            let cy = (rect.top + rect.bottom) / 2;
            let half = (5.0 * l.s).round() as i32;
            let color = if hovered && hot == Hot::Close { C_WHITE } else { C_SOFT };
            if hot == Hot::Close {
                draw_line(hdc, cx - half, cy - half, cx + half, cy + half, color, l.s);
                draw_line(hdc, cx - half, cy + half, cx + half, cy - half, color, l.s);
            } else {
                draw_line(hdc, cx - half, cy, cx + half, cy, color, l.s);
            }
        }
    }

    unsafe fn draw_hero(&self, hdc: HDC, fonts: &Fonts, l: &Layout) {
        let s = |v: f32| (v * l.s).round() as i32;
        round_rect(hdc, &l.hero, s(4.0), C_INK, C_INK, 1);
        let x = l.hero.left + s(20.0);
        let y = l.hero.top + s(15.0);
        draw_text(
            hdc,
            loc::t("ApplySwitchHeaderUpper"),
            x,
            y,
            fonts.mono_small,
            C_SIGNAL,
            0,
        );
        let headline = loc::t(self.status.headline_key());
        draw_text(
            hdc,
            headline,
            x,
            y + s(16.0),
            fonts.hero,
            if self.status.is_failure() { C_SIGNAL } else { C_WHITE },
            0,
        );
        let summary = self.status.summary();
        let content_right = l.hero_toggle.left - s(10.0);
        let summary_rect = RECT {
            left: x,
            top: y + s(60.0),
            right: content_right.max(x + s(80.0)),
            bottom: y + s(108.0),
        };
        draw_text_wrapped(hdc, &summary, &summary_rect, fonts.small, C_SOFT);
        let detail = self.status.detail_text();
        if !detail.is_empty() {
            let detail_rect = RECT {
                left: x,
                top: y + s(108.0),
                right: content_right.max(x + s(80.0)),
                bottom: y + s(126.0),
            };
            draw_text_clipped(hdc, detail, &detail_rect, fonts.mono_small, C_DIM);
        }
        self.draw_toggle(
            hdc,
            &l.hero_toggle,
            self.apply_enabled,
            self.hover == Hot::ApplyToggle || self.pressing == Hot::ApplyToggle,
            l.s,
            true,
        );
    }

    unsafe fn draw_toggle(
        &self,
        hdc: HDC,
        rect: &RECT,
        on: bool,
        hovered: bool,
        scale: f32,
        dark: bool,
    ) {
        let s = |v: f32| (v * scale).round() as i32;
        let radius = (rect.bottom - rect.top) / 2;
        let fill = if on {
            if hovered { C_SIGNAL_HOVER } else { C_SIGNAL }
        } else if dark {
            if hovered { 0x5E5650 } else { C_OFF_PILL }
        } else {
            C_OFF_PILL_LIGHT
        };
        rounded_fill(hdc, rect, radius, fill, fill, 1);
        let margin = s(4.0);
        let kr = radius - margin;
        let cy = (rect.top + rect.bottom) / 2;
        let cx = if on {
            rect.right - margin - kr
        } else {
            rect.left + margin + kr
        };
        let knob = C_WHITE;
        let brush = CreateSolidBrush(knob);
        let pen = CreatePen(PS_SOLID, 1, knob);
        let ob = SelectObject(hdc, brush as HGDIOBJ);
        let op = SelectObject(hdc, pen as HGDIOBJ);
        Ellipse(hdc, cx - kr, cy - kr, cx + kr, cy + kr);
        SelectObject(hdc, op);
        SelectObject(hdc, ob);
        DeleteObject(brush as HGDIOBJ);
        DeleteObject(pen as HGDIOBJ);
    }

    unsafe fn draw_settings(&self, hdc: HDC, fonts: &Fonts, l: &Layout) {
        let s = |v: f32| (v * l.s).round() as i32;
        round_rect(hdc, &l.settings, s(4.0), C_CARD, C_LINE, 1);
        let left = l.settings.left + s(16.0);
        // Start with Windows row.
        let row_top = l.settings.top;
        draw_text(
            hdc,
            loc::t("KeepActiveHeader"),
            left,
            row_top + s(13.0),
            fonts.body,
            C_INK,
            0,
        );
        draw_text(
            hdc,
            loc::t("PersistenceHint"),
            left,
            row_top + s(34.0),
            fonts.smaller,
            C_MUTED,
            0,
        );
        self.draw_toggle(
            hdc,
            &l.startup_toggle,
            self.startup_enabled,
            self.hover == Hot::StartupToggle || self.pressing == Hot::StartupToggle,
            l.s,
            false,
        );
        let divider_y = l.specs_row.top;
        fill_rect(
            hdc,
            &RECT {
                left: left,
                top: divider_y,
                right: l.settings.right - s(16.0),
                bottom: divider_y + 1,
            },
            C_LINE,
        );
        // Windows specifications row.
        if self.hover == Hot::SpecsRow {
            let r = RECT {
                left: l.settings.left + 1,
                top: l.specs_row.top + 1,
                right: l.settings.right - 1,
                bottom: l.specs_row.bottom - 1,
            };
            fill_rect(hdc, &r, C_HOVER_LIGHT);
        }
        draw_text(
            hdc,
            loc::t("WindowsSpecsTitle"),
            left,
            l.specs_row.top + s(10.0),
            fonts.body,
            C_INK,
            0,
        );
        let specs = self
            .specs
            .as_ref()
            .expect("Windows specs are loaded before painting");
        let summary = specs.summary().join(" · ");
        let summary_rect = RECT {
            left,
            top: l.specs_row.top + s(30.0),
            right: l.specs_row.right - s(90.0),
            bottom: l.specs_row.bottom - s(4.0),
        };
        draw_text_clipped(hdc, &summary, &summary_rect, fonts.smaller, C_MUTED);
        let expand_label = loc::t(if self.specs_expanded {
            "CollapseDetails"
        } else {
            "Details"
        });
        let label_w = text_width(hdc, expand_label, fonts.smaller);
        let label_x = l.specs_row.right - s(16.0) - label_w - s(16.0);
        draw_text(
            hdc,
            expand_label,
            label_x,
            l.specs_row.top + s(18.0),
            fonts.smaller,
            C_MUTED,
            0,
        );
        let chevron_cx = l.specs_row.right - s(16.0) - s(5.0);
        let chevron_cy = l.specs_row.top + s(24.0);
        let cw = s(4.0);
        if self.specs_expanded {
            draw_line(hdc, chevron_cx - cw, chevron_cy + cw / 2, chevron_cx, chevron_cy - cw / 2, C_MUTED, l.s);
            draw_line(hdc, chevron_cx, chevron_cy - cw / 2, chevron_cx + cw, chevron_cy + cw / 2, C_MUTED, l.s);
        } else {
            draw_line(hdc, chevron_cx - cw, chevron_cy - cw / 2, chevron_cx, chevron_cy + cw / 2, C_MUTED, l.s);
            draw_line(hdc, chevron_cx, chevron_cy + cw / 2, chevron_cx + cw, chevron_cy - cw / 2, C_MUTED, l.s);
        }
        if self.specs_expanded {
            let rows = [
                ("SpecEdition", specs.edition.clone()),
                ("SpecVersion", specs.display_version.clone()),
                ("SpecInstalled", specs.install_date.clone()),
                ("SpecEvaluation", specs.evaluation_end_date.clone()),
                ("SpecOsBuild", specs.os_build.clone()),
                (
                    "SpecExperience",
                    if specs.experience_pack_version.is_empty() {
                        "—".to_string()
                    } else {
                        loc::tf(
                            "FeatureExperiencePackName",
                            &[&specs.experience_pack_version],
                        )
                    },
                ),
            ];
            let mut y = l.specs_panel.top + s(4.0);
            let row_h = s(20.0);
            let label_w = s(96.0);
            for (key, value) in rows {
                draw_text(hdc, loc::t(key), left, y, fonts.spec, C_MUTED, 0);
                let value_rect = RECT {
                    left: left + label_w,
                    top: y,
                    right: l.specs_panel.right - s(6.0),
                    bottom: y + row_h,
                };
                draw_text_clipped(hdc, &value, &value_rect, fonts.spec, C_TEXT_DARK);
                y += row_h;
            }
            draw_text(
                hdc,
                &specs::system_architecture_role(),
                left,
                y + s(2.0),
                fonts.smaller,
                C_MUTED,
                0,
            );
        }
    }

    unsafe fn draw_footer(&self, hdc: HDC, fonts: &Fonts, l: &Layout) -> Vec<(RECT, &'static str)> {
        let s = |v: f32| (v * l.s).round() as i32;
        fill_rect(
            hdc,
            &RECT {
                left: 0,
                top: l.footer_top,
                right: l.w,
                bottom: l.h,
            },
            C_PAPER,
        );
        fill_rect(
            hdc,
            &RECT {
                left: 0,
                top: l.footer_top,
                right: l.w,
                bottom: l.footer_top + 1,
            },
            C_LINE,
        );
        let pad = s(20.0);
        let note_w = l.lang_btn.left - pad - s(12.0);
        let note_rect = RECT {
            left: pad,
            top: l.footer_top + s(10.0),
            right: pad + note_w.max(s(80.0)),
            bottom: l.footer_top + s(84.0),
        };
        draw_text_wrapped(hdc, loc::t("FooterDisclaimer"), &note_rect, fonts.footer, C_MUTED);
        let note_h = measure_wrapped(hdc, loc::t("FooterDisclaimer"), fonts.footer, note_w.max(1));

        // Rich credits line: clickable links are drawn underlined and recorded for hit testing.
        let mut links: Vec<(RECT, &'static str)> = Vec::new();
        let line_h = s(15.0);
        let right = l.w - pad;
        let mut x = pad;
        let mut y = note_rect.top + note_h + s(7.0);
        for token in credit_tokens() {
            let tw = text_width(hdc, token.text, fonts.footer);
            if x > pad && x + tw > right {
                x = pad;
                y += line_h;
            }
            if y + line_h > l.h - s(2.0) {
                break;
            }
            match token.url {
                Some(url) => {
                    let index = links.len();
                    let hovered = self.hover == Hot::Link(index);
                    let color = if hovered { C_SIGNAL } else { C_LINK };
                    draw_text(hdc, token.text, x, y, fonts.footer, color, 0);
                    let pen_w = ((0.8 * l.s).round() as i32).max(1);
                    draw_underline(hdc, x, y + s(12.0), x + tw, color, pen_w);
                    links.push((
                        RECT {
                            left: x,
                            top: y,
                            right: x + tw,
                            bottom: y + line_h,
                        },
                        url,
                    ));
                }
                None => {
                    draw_text(hdc, token.text, x, y, fonts.footer, C_MUTED, 0);
                }
            }
            x += tw;
        }

        // Language selector button.
        let hovered = self.hover == Hot::Language;
        round_rect(
            hdc,
            &l.lang_btn,
            s(4.0),
            if hovered { C_HOVER_LIGHT } else { C_CARD },
            C_LINE,
            1,
        );
        let label = Self::language_label(loc::preference());
        let rect = l.lang_btn;
        draw_text_centered(hdc, label, &rect, fonts.smaller, C_INK);
        links
    }
}

// ---- GDI helpers -----------------------------------------------------------

unsafe fn fill_rect(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rect, brush);
    DeleteObject(brush as HGDIOBJ);
}

unsafe fn rounded_fill(hdc: HDC, rect: &RECT, radius: i32, fill: COLORREF, stroke: COLORREF, stroke_w: i32) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, stroke_w, stroke);
    let ob = SelectObject(hdc, brush as HGDIOBJ);
    let op = SelectObject(hdc, pen as HGDIOBJ);
    RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius * 2, radius * 2);
    SelectObject(hdc, op);
    SelectObject(hdc, ob);
    DeleteObject(brush as HGDIOBJ);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn round_rect(hdc: HDC, rect: &RECT, radius: i32, fill: COLORREF, stroke: COLORREF, stroke_w: i32) {
    rounded_fill(hdc, rect, radius, fill, stroke, stroke_w);
}

unsafe fn draw_line(hdc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF, scale: f32) {
    let width = ((1.4 * scale).round() as i32).max(1);
    let pen = CreatePen(PS_SOLID, width, color);
    let op = SelectObject(hdc, pen as HGDIOBJ);
    MoveToEx(hdc, x1, y1, ptr::null_mut());
    LineTo(hdc, x2, y2);
    SelectObject(hdc, op);
    DeleteObject(pen as HGDIOBJ);
}

unsafe fn draw_underline(hdc: HDC, x1: i32, y: i32, x2: i32, color: COLORREF, width: i32) {
    let pen = CreatePen(PS_SOLID, width.max(1), color);
    let op = SelectObject(hdc, pen as HGDIOBJ);
    MoveToEx(hdc, x1, y, ptr::null_mut());
    LineTo(hdc, x2, y);
    SelectObject(hdc, op);
    DeleteObject(pen as HGDIOBJ);
}

fn open_url(url: &str) {
    let verb: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            ptr::null(),
            ptr::null(),
            1,
        );
    }
}

unsafe fn text_width(hdc: HDC, text: &str, font: HFONT) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let old = SelectObject(hdc, font as HGDIOBJ);
    let mut size = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(hdc, wide.as_ptr(), wide.len() as i32, &mut size);
    SelectObject(hdc, old);
    size.cx
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    x: i32,
    y: i32,
    font: HFONT,
    color: COLORREF,
    extra_flags: u32,
) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut rect = RECT {
        left: x,
        top: y,
        right: x + 2000,
        bottom: y + 200,
    };
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT as i32);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        wide.len() as i32,
        &mut rect,
        DT_SINGLELINE | DT_NOPREFIX | DT_LEFT | DT_TOP | extra_flags,
    );
    SelectObject(hdc, old);
}

unsafe fn draw_text_centered(hdc: HDC, text: &str, rect: &RECT, font: HFONT, color: COLORREF) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut r = *rect;
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT as i32);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        wide.len() as i32,
        &mut r,
        DT_SINGLELINE | DT_NOPREFIX | DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old);
}

unsafe fn draw_text_clipped(hdc: HDC, text: &str, rect: &RECT, font: HFONT, color: COLORREF) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut r = *rect;
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT as i32);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        wide.len() as i32,
        &mut r,
        DT_SINGLELINE | DT_NOPREFIX | DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old);
}

unsafe fn draw_text_wrapped(hdc: HDC, text: &str, rect: &RECT, font: HFONT, color: COLORREF) {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut r = *rect;
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT as i32);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        wide.len() as i32,
        &mut r,
        DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_TOP,
    );
    SelectObject(hdc, old);
}

unsafe fn measure_wrapped(hdc: HDC, text: &str, font: HFONT, width: i32) -> i32 {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut r = RECT {
        left: 0,
        top: 0,
        right: width.max(1),
        bottom: 0,
    };
    let old = SelectObject(hdc, font as HGDIOBJ);
    SetBkMode(hdc, TRANSPARENT as i32);
    DrawTextW(
        hdc,
        wide.as_ptr(),
        wide.len() as i32,
        &mut r,
        DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_TOP,
    );
    SelectObject(hdc, old);
    r.bottom - r.top
}

// ---- Window procedure ------------------------------------------------------

unsafe fn state_from_hwnd(hwnd: HWND) -> *mut AppState {
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CREATESTRUCTW;
        if !cs.is_null() {
            let state_ptr = (*cs).lpCreateParams as isize;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = state_from_hwnd(hwnd);
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;
    match msg {
        WM_CREATE => {
            state.init(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            state.paint(hwnd);
            0
        }
        WM_NCCALCSIZE => {
            if wparam != 0 { 0 } else { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_NCHITTEST => {
            let x = (lparam & 0xffff) as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as i16 as i32;
            let mut pt = POINT { x, y };
            ScreenToClient(hwnd, &mut pt);
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            let edge = (6.0 * state.scale).round() as i32;
            let w = rect.right;
            let h = rect.bottom;
            let on_left = pt.x < edge;
            let on_right = pt.x >= w - edge;
            let on_top = pt.y < edge;
            let on_bottom = pt.y >= h - edge;
            let result = if on_top && on_left {
                HTTOPLEFT
            } else if on_top && on_right {
                HTTOPRIGHT
            } else if on_bottom && on_left {
                HTBOTTOMLEFT
            } else if on_bottom && on_right {
                HTBOTTOMRIGHT
            } else if on_left {
                HTLEFT
            } else if on_right {
                HTRIGHT
            } else if on_top {
                HTTOP
            } else if on_bottom {
                HTBOTTOM
            } else {
                let layout = state.layout(w, h);
                if pt.y < layout.header_h
                    && !in_rect(&layout.close_btn, pt.x, pt.y)
                    && !in_rect(&layout.min_btn, pt.x, pt.y)
                {
                    HTCAPTION
                } else {
                    HTCLIENT
                }
            };
            result as LRESULT
        }
        WM_SETCURSOR => {
            let hit = (lparam & 0xffff) as u32;
            if hit == HTCLIENT {
                let layout = state.client_layout();
                let clickable = matches!(
                    state.hover,
                    Hot::ApplyToggle
                        | Hot::StartupToggle
                        | Hot::SpecsRow
                        | Hot::Language
                        | Hot::Close
                        | Hot::Minimize
                        | Hot::Link(_)
                );
                let cursor = LoadCursorW(
                    ptr::null_mut(),
                    if clickable { 32649u16 as *const u16 } else { 32512u16 as *const u16 },
                );
                windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(cursor);
                let _ = layout;
                1
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xffff) as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as i16 as i32;
            let layout = state.client_layout();
            let hot = state.hit_test(x, y, &layout);
            if hot != state.hover {
                state.hover = hot;
                state.invalidate();
            }
            if !state.mouse_tracking {
                state.mouse_tracking = true;
                let mut tme: TRACKMOUSEEVENT = std::mem::zeroed();
                tme.cbSize = std::mem::size_of::<TRACKMOUSEEVENT>() as u32;
                tme.dwFlags = 0x0000_0002; // TME_LEAVE
                tme.hwndTrack = hwnd;
                TrackMouseEvent(&mut tme);
            }
            0
        }
        WM_MOUSELEAVE => {
            state.mouse_tracking = false;
            if state.hover != Hot::None {
                state.hover = Hot::None;
                state.invalidate();
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xffff) as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as i16 as i32;
            let layout = state.client_layout();
            let hot = state.hit_test(x, y, &layout);
            if hot != Hot::None {
                state.pressing = hot;
                SetCapture(hwnd);
                state.invalidate();
            }
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xffff) as i16 as i32;
            let y = ((lparam >> 16) & 0xffff) as i16 as i32;
            let layout = state.client_layout();
            let hot = state.hit_test(x, y, &layout);
            let pressed = state.pressing;
            state.pressing = Hot::None;
            ReleaseCapture();
            if hot != Hot::None && hot == pressed {
                state.activate(hot, &layout);
            }
            state.invalidate();
            0
        }
        WM_TIMER => {
            let id = wparam;
            if id == TIMER_MONITOR {
                state.drain_monitor_events();
                0
            } else if id == TIMER_TRAY_RETRY {
                state.tray_add();
                0
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xffff) as u32;
            if new_dpi > 0 {
                state.scale = new_dpi as f32 / 96.0;
                if state.fonts.is_some() {
                    state.rebuild_fonts();
                }
                let w = (WINDOW_WIDTH_DIP * state.scale as f64).round() as i32;
                let h = (state.desired_height_dip() * state.scale as f64).round() as i32;
                let suggested = lparam as *const RECT;
                let (x, y) = if suggested.is_null() {
                    (0, 0)
                } else {
                    ((*suggested).left, (*suggested).top)
                };
                SetWindowPos(hwnd, ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
                state.invalidate();
            }
            0
        }
        WM_CLOSE => {
            state.hide_to_tray();
            0
        }
        uwd_core::instance::WM_APP_QUIT => {
            // A newly launched instance takes over: exit cleanly so the tray
            // icon is removed and the monitor thread stops.
            state.exiting = true;
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            if let Some(monitor) = state.monitor.take() {
                monitor.send(MonitorCommand::Shutdown);
            }
            state.tray_remove();
            unsafe {
                KillTimer(hwnd, TIMER_MONITOR);
                PostQuitMessage(0);
            }
            0
        }
        WM_TRAY_CALLBACK => {
            let notification = (lparam as u32) & 0xffff;
            match notification {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => state.show_window(),
                WM_RBUTTONUP => state.show_tray_menu(),
                _ => {}
            }
            0
        }
        _ => {
            if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                state.tray_added = false;
                state.tray_add();
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

pub fn run(background: bool) -> i32 {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        diagnostics::write(&format!(
            "Starting UWD {} ({}) mode={} path={:?}",
            uwd_core::VERSION,
            pe::arch_name(),
            if background { "background" } else { "window" },
            std::env::current_exe().ok()
        ));
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name: Vec<u16> = "Uwd3Window"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hcursor = LoadCursorW(ptr::null_mut(), 32512u16 as *const u16);
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.style = 0x0002 | 0x0001; // CS_HREDRAW | CS_VREDRAW
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = hinstance;
        wc.hCursor = hcursor;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassExW(&wc);

        let state_ptr = Box::into_raw(Box::new(AppState::new(background)));
        let title: Vec<u16> = loc::t("AppName")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let dpi = {
            let screen_dc = windows_sys::Win32::Graphics::Gdi::GetDC(ptr::null_mut());
            let d = windows_sys::Win32::Graphics::Gdi::GetDeviceCaps(screen_dc, 88); // LOGPIXELSX
            ReleaseDC(ptr::null_mut(), screen_dc);
            if d > 0 { d as f32 / 96.0 } else { 1.0 }
        };
        let w = (WINDOW_WIDTH_DIP * dpi as f64).round() as i32;
        let h = (BASE_HEIGHT_DIP * dpi as f64).round() as i32;
        let screen_w = GetSystemMetrics(0);
        let screen_h = GetSystemMetrics(1);
        let x = ((screen_w - w) / 2).max(0);
        let y = ((screen_h - h) / 2).max(0);
        let style = WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_SYSMENU;
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            x,
            y,
            w,
            h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            state_ptr as *const c_void,
        );
        if hwnd.is_null() {
            let err = GetLastError();
            let msg = format!("CreateWindowExW failed: {err}");
            diagnostics::write(&msg);
            let caption: Vec<u16> = loc::t("StartupFailedCaption")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let text: Vec<u16> = loc::tf("StartupFailedMessage", &[&msg])
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            MessageBoxW(ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10);
            return 1;
        }
        if !background {
            let state_ref = &mut *state_ptr;
            state_ref.ensure_window_ui();
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            SetForegroundWindow(hwnd);
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Reclaim state after the loop; clean up GDI / icon handles.
        let mut state = Box::from_raw(state_ptr);
        if !state.tray_icon.is_null() {
            DestroyIcon(state.tray_icon);
        }
        if !state.header_icon.is_null() {
            DestroyIcon(state.header_icon);
        }
        if let Some(fonts) = state.fonts.take() {
            fonts.destroy();
        }
        if !state.header_icon.is_null() {
            DestroyIcon(state.header_icon);
        }
        if !state.window_small_icon.is_null() {
            DestroyIcon(state.window_small_icon);
        }
        0
    }
}
