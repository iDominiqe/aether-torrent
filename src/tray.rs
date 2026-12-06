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
                DestroyMenu, DestroyWindow, GWLP_USERDATA, GetCursorPos, HICON, HMENU,
                HWND_MESSAGE, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, PostMessageW,
                RegisterClassW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu,
                WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
                WNDCLASSW,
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
    const CMD_CYCLE_STYLE: u32 = 1006;
    const CMD_QUIT: u32 = 1007;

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

            let (theme, lang) = {
                let guard = config.read().unwrap_or_else(|e| e.into_inner());
                (guard.theme.clone(), guard.language.clone())
            };

            let state_ptr = Box::into_raw(Box::new(TrayState {
                proxy,
                config,
                engine,
            }));
            // SAFETY: Stores pointer to `TrayState` in `GWLP_USERDATA`; reclaimed in `Drop`.
            unsafe {
                set_userdata_ptr(hwnd, state_ptr);
            }

            let hicon = icon::build_win32_hicon(&theme, 32).unwrap_or(null_mut());
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_ID;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = TRAY_CALLBACK_MSG;
            nid.hIcon = hicon;
            let initial_tip = match lang.as_str() {
                "ru" => "Aether — Ожидание",
                "fr" => "Aether — En attente",
                _ => "Aether — Idle",
            };
            nid.szTip = wide_fixed(initial_tip);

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
            nid.szTip = wide_fixed(text);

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
            nid.szInfoTitle = wide_fixed(title);
            nid.szInfo = wide_fixed(body);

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

                    let ptr = get_userdata_ptr(self.hwnd);
                    if !ptr.is_null() {
                        set_userdata_ptr(self.hwnd, null_mut());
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

    #[cfg(target_pointer_width = "64")]
    unsafe fn set_userdata_ptr(hwnd: HWND, ptr: *mut TrayState) {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                ptr as isize,
            );
        }
    }

    #[cfg(target_pointer_width = "32")]
    unsafe fn set_userdata_ptr(hwnd: HWND, ptr: *mut TrayState) {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                ptr as i32,
            );
        }
    }

    #[cfg(target_pointer_width = "64")]
    unsafe fn get_userdata_ptr(hwnd: HWND) -> *mut TrayState {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA)
                as *mut TrayState
        }
    }

    #[cfg(target_pointer_width = "32")]
    unsafe fn get_userdata_ptr(hwnd: HWND) -> *mut TrayState {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA)
                as *mut TrayState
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
            let state_ptr = unsafe { get_userdata_ptr(hwnd) };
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
        let (gaming_active, widget_enabled, lang, widget_style) = {
            let guard = state.config.read().unwrap_or_else(|e| e.into_inner());
            (
                guard.speed_profile == "gaming",
                guard.show_mini_widget,
                guard.language.clone(),
                guard.widget_style.clone(),
            )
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
        let down_str = fmt_speed_short(snap.total_download_bps, &lang);
        let up_str = fmt_speed_short(snap.total_upload_bps, &lang);

        let style_name = match (lang.as_str(), widget_style.as_str()) {
            ("ru", "island") => "Dynamic Island",
            ("ru", "corner_card") => "Карточка справа",
            ("ru", "cyber_bar") => "Полоса скорости",
            ("ru", "orb") => "Сфера",
            ("fr", "island") => "Dynamic Island",
            ("fr", "corner_card") => "Carte HUD",
            ("fr", "cyber_bar") => "Barre vitesse",
            ("fr", "orb") => "Orbe",
            (_, "island") => "Dynamic Island",
            (_, "corner_card") => "HUD Card",
            (_, "cyber_bar") => "Speed Bar",
            (_, "orb") => "Cosmic Orb",
            _ => "Dynamic Island",
        };

        let (
            stat_line_1,
            lbl_open,
            lbl_widget,
            lbl_style,
            lbl_gaming,
            lbl_pause,
            lbl_resume,
            lbl_quit,
        ) = match lang.as_str() {
            "ru" => (
                format!("Aether · Активно: {active_count} · Пиров: {peers_count}"),
                "Открыть Aether",
                format!("Виджет ({style_name})"),
                "Сменить стиль виджета",
                "Игровой режим (низкий пинг)",
                "Приостановить все загрузки",
                "Возобновить все загрузки",
                "Выход из Aether",
            ),
            "fr" => (
                format!("Aether · Actifs : {active_count} · Pairs : {peers_count}"),
                "Ouvrir Aether",
                format!("Widget ({style_name})"),
                "Changer le style du widget",
                "Mode Jeu (ping réduit)",
                "Tout mettre en pause",
                "Tout reprendre",
                "Quitter Aether",
            ),
            _ => (
                format!("Aether · Active: {active_count} · Peers: {peers_count}"),
                "Open Aether",
                format!("Desktop Widget ({style_name})"),
                "Switch Widget Style",
                "Gaming Mode (Low Ping)",
                "Pause All Torrents",
                "Resume All Torrents",
                "Quit Aether",
            ),
        };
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
            append_item(menu, MF_STRING, CMD_SHOW as usize, lbl_open);
            append_item(
                menu,
                MF_STRING | if widget_enabled { MF_CHECKED } else { 0 },
                CMD_TOGGLE_WIDGET as usize,
                &lbl_widget,
            );
            append_item(menu, MF_STRING, CMD_CYCLE_STYLE as usize, lbl_style);
            append_item(
                menu,
                MF_STRING | if gaming_active { MF_CHECKED } else { 0 },
                CMD_GAMING as usize,
                lbl_gaming,
            );
            append_item(menu, MF_STRING, CMD_PAUSE_ALL as usize, lbl_pause);
            append_item(menu, MF_STRING, CMD_RESUME_ALL as usize, lbl_resume);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            append_item(menu, MF_STRING, CMD_QUIT as usize, lbl_quit);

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
                CMD_CYCLE_STYLE => {
                    let _ = state.proxy.send_event(UserEvent::CycleWidgetStyle);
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

    pub fn fmt_speed_short(bps: u64, lang: &str) -> String {
        let units = match lang {
            "ru" => ["Б/с", "КБ/с", "МБ/с", "ГБ/с"],
            "fr" => ["o/s", "Ko/s", "Mo/s", "Go/s"],
            _ => ["B/s", "KB/s", "MB/s", "GB/s"],
        };
        if bps == 0 {
            return format!("0 {}", units[0]);
        }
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

    fn wide_fixed<const N: usize>(text: &str) -> [u16; N] {
        let mut buf = [0u16; N];
        if N > 0 {
            for (i, ch) in text.encode_utf16().take(N - 1).enumerate() {
                buf[i] = ch;
            }
        }
        buf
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

    pub fn fmt_speed_short(bps: u64, _lang: &str) -> String {
        format!("{bps} B/s")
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
