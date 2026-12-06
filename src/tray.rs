use std::sync::{Arc, RwLock};

use tao::event_loop::EventLoopProxy;

use crate::{config::AppConfig, engine::EngineHandle, window::UserEvent};

#[cfg(target_os = "windows")]
mod imp {
    use std::{
        ptr::{null, null_mut},
        sync::{Arc, RwLock},
    };

    use tao::event_loop::EventLoopProxy;
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
                NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONDATAW_0, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
                DestroyMenu, DestroyWindow, GWLP_USERDATA, GetCursorPos, GetWindowLongPtrW,
                HICON, HMENU, HWND_MESSAGE, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
                PostMessageW, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW,
                TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_APP, WM_CONTEXTMENU,
                WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
            },
        },
    };

    use crate::{
        config::AppConfig,
        engine::EngineHandle,
        icon,
        models::TorrentStatusKind,
        window::UserEvent,
    };

    const TRAY_CALLBACK_MSG: u32 = WM_APP + 42;
    const TRAY_ICON_ID: u32 = 1;

    const CMD_SHOW: u32 = 1001;
    const CMD_GAMING: u32 = 1002;
    const CMD_PAUSE_ALL: u32 = 1003;
    const CMD_RESUME_ALL: u32 = 1004;
    const CMD_TOGGLE_WIDGET: u32 = 1005;
    const CMD_QUIT: u32 = 1006;

    struct TrayState {
        proxy: EventLoopProxy<UserEvent>,
        config: Arc<RwLock<AppConfig>>,
        engine: EngineHandle,
    }

    pub struct SystemTray {
        hwnd: HWND,
        hicon: HICON,
    }

    impl SystemTray {
        pub fn new(
            proxy: EventLoopProxy<UserEvent>,
            config: Arc<RwLock<AppConfig>>,
            engine: EngineHandle,
        ) -> Self {
            let class_name = to_wide("AetherTrayMessageWindow");
            // SAFETY: `GetModuleHandleW(null())` retrieves the current process module handle.
            let hinstance = unsafe { GetModuleHandleW(null()) };

            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance,
                lpszClassName: class_name.as_ptr(),
                ..unsafe { std::mem::zeroed() }
            };
            // SAFETY: Registers a window class with a valid null-terminated UTF-16 name.
            unsafe {
                RegisterClassW(&wc);
            }

            let title = to_wide("AetherTray");
            // SAFETY: Creates a message-only window owned by the GUI thread.
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    null_mut(),
                    hinstance,
                    null(),
                )
            };

            let theme = {
                let guard = config.read().unwrap_or_else(|e| e.into_inner());
                guard.theme.clone()
            };

            let state_ptr = Box::into_raw(Box::new(TrayState {
                proxy,
                config,
                engine,
            }));
            // SAFETY: Stores a leaked heap pointer to `TrayState` in `GWLP_USERDATA`; freed in `Drop`.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            }

            let hicon = icon::build_win32_hicon(&theme, 32).unwrap_or(null_mut());
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_ID;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = TRAY_CALLBACK_MSG;
            nid.hIcon = hicon;
            write_wide_fixed(&mut nid.szTip, "Aether — Ожидание");

            // SAFETY: `nid` is initialized with valid size, message window `hwnd`, and icon handle.
            unsafe {
                Shell_NotifyIconW(NIM_ADD, &nid);
            }

            Self { hwnd, hicon }
        }

        pub fn update_tooltip(&self, text: &str) {
            if self.hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = TRAY_ICON_ID;
            nid.uFlags = NIF_TIP;
            write_wide_fixed(&mut nid.szTip, text);

            // SAFETY: Updates tooltip text on existing tray icon for `self.hwnd`.
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }

        pub fn update_theme_icon(&mut self, theme: &str) {
            if self.hwnd.is_null() {
                return;
            }
            if let Some(new_icon) = icon::build_win32_hicon(theme, 32) {
                let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = TRAY_ICON_ID;
                nid.uFlags = NIF_ICON;
                nid.hIcon = new_icon;

                // SAFETY: Updates existing tray icon for `self.hwnd` then frees previous `HICON`.
                unsafe {
                    Shell_NotifyIconW(NIM_MODIFY, &nid);
                    if !self.hicon.is_null() {
                        DestroyIcon(self.hicon);
                    }
                }
                self.hicon = new_icon;
            }
        }

        pub fn show_balloon(&self, title: &str, body: &str) {
            if self.hwnd.is_null() {
                return;
            }
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = TRAY_ICON_ID;
            nid.uFlags = NIF_INFO;
            nid.Anonymous = NOTIFYICONDATAW_0 { uTimeout: 4000 };
            nid.dwInfoFlags = NIIF_INFO;
            write_wide_fixed(&mut nid.szInfoTitle, title);
            write_wide_fixed(&mut nid.szInfo, body);

            // SAFETY: Sends a balloon notification for the existing tray icon.
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }
    }

    impl Drop for SystemTray {
        fn drop(&mut self) {
            // SAFETY: Removes tray icon, destroys window & HICON, and reclaims `TrayState`.
            unsafe {
                if !self.hwnd.is_null() {
                    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = self.hwnd;
                    nid.uID = TRAY_ICON_ID;
                    Shell_NotifyIconW(NIM_DELETE, &nid);

                    let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut TrayState;
                    if !ptr.is_null() {
                        SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                        drop(Box::from_raw(ptr));
                    }
                    DestroyWindow(self.hwnd);
                    self.hwnd = null_mut();
                }
                if !self.hicon.is_null() {
                    DestroyIcon(self.hicon);
                    self.hicon = null_mut();
                }
            }
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == TRAY_CALLBACK_MSG {
            let ev = (lparam as u32) & 0xFFFF;
            // SAFETY: Pointer in `GWLP_USERDATA` remains valid for lifetime of `SystemTray`.
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayState };
            if !state_ptr.is_null() {
                let state = unsafe { &*state_ptr };
                match ev {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        let _ = state.proxy.send_event(UserEvent::ShowWindow);
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        show_context_menu(hwnd, state);
                    }
                    _ => {}
                }
            }
            return 0;
        }
        // SAFETY: Standard fallback message handler for all unhandled messages.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    fn show_context_menu(hwnd: HWND, state: &TrayState) {
        let (gaming_active, widget_enabled) = {
            let guard = state.config.read().unwrap_or_else(|e| e.into_inner());
            (guard.speed_profile == "gaming", guard.show_mini_widget)
        };
        let snap = state.engine.snapshot();
        let active_count = snap
            .torrents
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    TorrentStatusKind::Downloading
                        | TorrentStatusKind::Seeding
                        | TorrentStatusKind::Initializing
                )
            })
            .count();
        let peers_count = snap.all_peers.len();
        let down_str = fmt_speed_short(snap.total_download_bps);
        let up_str = fmt_speed_short(snap.total_upload_bps);

        let stat_line_1 = format!("Aether · Активно: {active_count} · Пиров: {peers_count}");
        let stat_line_2 = format!("↓ {down_str}  ·  ↑ {up_str}");

        // SAFETY: Creates and shows a temporary Win32 popup menu anchored at the cursor.
        unsafe {
            let menu: HMENU = CreatePopupMenu();
            if menu.is_null() {
                return;
            }

            append_item(menu, MF_STRING | MF_GRAYED, 0, &stat_line_1);
            append_item(menu, MF_STRING | MF_GRAYED, 0, &stat_line_2);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            append_item(menu, MF_STRING, CMD_SHOW as usize, "Открыть Aether");
            append_item(
                menu,
                MF_STRING | if widget_enabled { MF_CHECKED } else { 0 },
                CMD_TOGGLE_WIDGET as usize,
                "Мини-виджет справа внизу",
            );
            append_item(
                menu,
                MF_STRING | if gaming_active { MF_CHECKED } else { 0 },
                CMD_GAMING as usize,
                "Игровой режим (оптимизация пинга)",
            );
            append_item(
                menu,
                MF_STRING,
                CMD_PAUSE_ALL as usize,
                "Приостановить все загрузки",
            );
            append_item(
                menu,
                MF_STRING,
                CMD_RESUME_ALL as usize,
                "Возобновить все загрузки",
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            append_item(menu, MF_STRING, CMD_QUIT as usize, "Выход из Aether");

            let mut pt = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            let _ = PostMessageW(hwnd, WM_NULL, 0, 0);
            let _ = DestroyMenu(menu);

            match cmd as u32 {
                CMD_SHOW => {
                    let _ = state.proxy.send_event(UserEvent::ShowWindow);
                }
                CMD_TOGGLE_WIDGET => {
                    let _ = state.proxy.send_event(UserEvent::ToggleMiniWidget);
                }
                CMD_GAMING => {
                    let _ = state.proxy.send_event(UserEvent::ToggleGamingMode);
                }
                CMD_PAUSE_ALL => {
                    let _ = state.proxy.send_event(UserEvent::PauseAll);
                }
                CMD_RESUME_ALL => {
                    let _ = state.proxy.send_event(UserEvent::ResumeAll);
                }
                CMD_QUIT => {
                    let _ = state.proxy.send_event(UserEvent::QuitApp);
                }
                _ => {}
            }
        }
    }

    pub fn fmt_speed_short(bps: u64) -> String {
        if bps == 0 {
            return "0 Б/с".to_string();
        }
        let units = ["Б/с", "КБ/с", "МБ/с", "ГБ/с"];
        let mut val = bps as f64;
        let mut i = 0usize;
        while val >= 1024.0 && i + 1 < units.len() {
            val /= 1024.0;
            i += 1;
        }
        if i == 0 {
            format!("{val:.0} {}", units[i])
        } else {
            format!("{val:.1} {}", units[i])
        }
    }

    unsafe fn append_item(menu: HMENU, flags: u32, id: usize, label: &str) {
        let wide = to_wide(label);
        unsafe {
            let _ = AppendMenuW(menu, flags, id, wide.as_ptr());
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn write_wide_fixed<const N: usize>(buf: &mut [u16; N], text: &str) {
        buf.fill(0);
        if N == 0 {
            return;
        }
        for (i, ch) in text.encode_utf16().take(N - 1).enumerate() {
            buf[i] = ch;
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use std::sync::{Arc, RwLock};
    use tao::event_loop::EventLoopProxy;
    use crate::{config::AppConfig, engine::EngineHandle, window::UserEvent};

    pub struct SystemTray;
    impl SystemTray {
        pub fn new(
            _proxy: EventLoopProxy<UserEvent>,
            _config: Arc<RwLock<AppConfig>>,
            _engine: EngineHandle,
        ) -> Self {
            Self
        }
        pub fn update_tooltip(&self, _text: &str) {}
        pub fn update_theme_icon(&mut self, _theme: &str) {}
        pub fn show_balloon(&self, _title: &str, _body: &str) {}
    }

    pub fn fmt_speed_short(bps: u64) -> String {
        format!("{bps} Б/с")
    }
}

pub use imp::{SystemTray, fmt_speed_short};

#[allow(dead_code)]
fn _assert_send_args(
    _: &EventLoopProxy<UserEvent>,
    _: &Arc<RwLock<AppConfig>>,
    _: &EngineHandle,
) {
}
