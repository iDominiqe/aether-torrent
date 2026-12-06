use std::{
    sync::{Arc, RwLock},
    time::Duration,
};

#[cfg(target_os = "windows")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowBuilderExtWindows;
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopProxy},
    window::{ResizeDirection, Window, WindowBuilder},
};
use wry::{DragDropEvent, WebView, WebViewBuilder};

use crate::{
    config::AppConfig,
    engine::{EngineCommand, EngineHandle},
    icon,
    models::TorrentStatusKind,
    tray::{SystemTray, fmt_speed_short},
};

/// Custom events routed from the WebView IPC / HTTP server / Tray to the native `tao` window loop.
#[derive(Debug, Clone)]
pub enum UserEvent {
    DragWindow,
    DragWidget,
    Minimize,
    ToggleMaximize,
    Close,
    QuitApp,
    ShowWindow,
    DismissWidget,
    ToggleMiniWidget,
    SyncTrayTooltip,
    Resize(ResizeDirection),
    ApplyThemeAndGlass,
    ToggleGamingMode,
    PauseAll,
    ResumeAll,
    SetDropOverlay(bool),
}

pub fn run_gui(
    event_loop: EventLoop<UserEvent>,
    port: u16,
    engine: EngineHandle,
    config: Arc<RwLock<AppConfig>>,
) -> anyhow::Result<()> {
    let initial_cfg = config.read().unwrap_or_else(|e| e.into_inner()).clone();
    let initial_icon = icon::build_tao_icon(&initial_cfg.theme).ok();
    let initial_bg = if initial_cfg.glass_effect {
        (0, 0, 0, 0)
    } else {
        initial_cfg.theme_solid_bg()
    };

    let main_window = WindowBuilder::new()
        .with_title("Aether")
        .with_inner_size(LogicalSize::new(1240.0, 780.0))
        .with_min_inner_size(LogicalSize::new(940.0, 600.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_background_color(initial_bg)
        .with_window_icon(initial_icon)
        .build(&event_loop)?;

    suppress_native_caption_buttons(&main_window);
    apply_window_effects(&main_window, &initial_cfg, true);

    let widget_builder = WindowBuilder::new()
        .with_title("Aether Статистика")
        .with_inner_size(LogicalSize::new(308.0, 114.0))
        .with_resizable(false)
        .with_maximizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_visible(false)
        .with_background_color(initial_bg);

    #[cfg(target_os = "windows")]
    let widget_builder = widget_builder.with_skip_taskbar(true);

    let widget_window = widget_builder.build(&event_loop)?;
    suppress_native_caption_buttons(&widget_window);
    apply_window_effects(&widget_window, &initial_cfg, false);
    position_widget_bottom_right(&widget_window);

    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();
    let ipc_proxy = proxy.clone();
    let dnd_proxy = proxy.clone();
    let dnd_engine = engine.clone();

    let url = format!("http://127.0.0.1:{port}/");
    let main_webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_url(&url)
        .with_ipc_handler(move |req| {
            let msg = req.body();
            match msg.as_str() {
                "drag" => {
                    let _ = ipc_proxy.send_event(UserEvent::DragWindow);
                }
                "minimize" => {
                    let _ = ipc_proxy.send_event(UserEvent::Minimize);
                }
                "toggle_maximize" => {
                    let _ = ipc_proxy.send_event(UserEvent::ToggleMaximize);
                }
                "close" => {
                    let _ = ipc_proxy.send_event(UserEvent::Close);
                }
                "quit" => {
                    let _ = ipc_proxy.send_event(UserEvent::QuitApp);
                }
                _ => {
                    if let Some(dir_str) = msg.strip_prefix("resize:")
                        && let Some(dir) = parse_resize_direction(dir_str)
                    {
                        let _ = ipc_proxy.send_event(UserEvent::Resize(dir));
                    }
                }
            }
        })
        .with_drag_drop_handler(move |event| {
            match event {
                DragDropEvent::Enter { .. } => {
                    let _ = dnd_proxy.send_event(UserEvent::SetDropOverlay(true));
                }
                DragDropEvent::Leave => {
                    let _ = dnd_proxy.send_event(UserEvent::SetDropOverlay(false));
                }
                DragDropEvent::Drop { paths, .. } => {
                    let _ = dnd_proxy.send_event(UserEvent::SetDropOverlay(false));
                    for path in paths {
                        let is_torrent = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.eq_ignore_ascii_case("torrent"))
                            .unwrap_or(false);
                        if is_torrent {
                            dnd_engine.send(EngineCommand::AddTorrentFile {
                                path,
                                output_folder: None,
                                start_paused: false,
                            });
                        } else {
                            let fname = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("файл");
                            dnd_engine.push_toast(
                                format!("«{fname}» не является .torrent файлом"),
                                true,
                            );
                        }
                    }
                }
                _ => {}
            }
            false
        })
        .build(&main_window)?;

    let widget_ipc_proxy = proxy.clone();
    let widget_url = format!("http://127.0.0.1:{port}/widget");
    let widget_webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_url(&widget_url)
        .with_ipc_handler(move |req| match req.body().as_str() {
            "widget_drag" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::DragWidget);
            }
            "widget_restore" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::ShowWindow);
            }
            "widget_dismiss" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::DismissWidget);
            }
            "widget_gaming" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::ToggleGamingMode);
            }
            _ => {}
        })
        .build(&widget_window)?;

    let tooltip_proxy = proxy.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            if tooltip_proxy.send_event(UserEvent::SyncTrayTooltip).is_err() {
                break;
            }
        }
    });

    let mut tray = Some(SystemTray::new(proxy, Arc::clone(&config), engine.clone()));
    let main_id = main_window.id();
    let widget_id = widget_window.id();

    let mut drop_overlay_shown = false;
    let mut was_maximized = main_window.is_maximized();
    let mut was_minimized = main_window.is_minimized();
    let mut widget_shown = false;
    let mut widget_dismissed = false;
    let mut tray_hint_shown = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if window_id == widget_id {
                    widget_dismissed = true;
                    set_widget_shown(&widget_window, &widget_webview, false, &mut widget_shown);
                    return;
                }
                if window_id == main_id {
                    handle_main_close(
                        &main_window,
                        &widget_window,
                        &widget_webview,
                        &engine,
                        &config,
                        &mut tray,
                        &mut tray_hint_shown,
                        &mut widget_shown,
                        &mut widget_dismissed,
                        control_flow,
                    );
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(_),
                ..
            } if window_id == main_id => {
                suppress_native_caption_buttons(&main_window);
                let is_max = main_window.is_maximized();
                if is_max != was_maximized {
                    was_maximized = is_max;
                    set_window_corner_preference(&main_window, is_max);
                    let js = if is_max {
                        "window.__setMaximized && window.__setMaximized(true);"
                    } else {
                        "window.__setMaximized && window.__setMaximized(false);"
                    };
                    let _ = main_webview.evaluate_script(js);
                }

                let is_min = main_window.is_minimized();
                if is_min && !was_minimized {
                    was_minimized = true;
                    let show_hud = config
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .show_mini_widget;
                    if show_hud && !widget_dismissed {
                        set_widget_shown(&widget_window, &widget_webview, true, &mut widget_shown);
                    }
                } else if !is_min && was_minimized && main_window.is_visible() {
                    was_minimized = false;
                    widget_dismissed = false;
                    set_widget_shown(&widget_window, &widget_webview, false, &mut widget_shown);
                }
            }
            Event::UserEvent(user_ev) => match user_ev {
                UserEvent::DragWindow => {
                    let _ = main_window.drag_window();
                }
                UserEvent::DragWidget => {
                    let _ = widget_window.drag_window();
                }
                UserEvent::Minimize => {
                    main_window.set_minimized(true);
                    was_minimized = true;
                    let show_hud = config
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .show_mini_widget;
                    if show_hud && !widget_dismissed {
                        set_widget_shown(&widget_window, &widget_webview, true, &mut widget_shown);
                    }
                }
                UserEvent::ToggleMaximize => {
                    main_window.set_maximized(!main_window.is_maximized());
                }
                UserEvent::Close => {
                    handle_main_close(
                        &main_window,
                        &widget_window,
                        &widget_webview,
                        &engine,
                        &config,
                        &mut tray,
                        &mut tray_hint_shown,
                        &mut widget_shown,
                        &mut widget_dismissed,
                        control_flow,
                    );
                }
                UserEvent::QuitApp => {
                    set_widget_shown(&widget_window, &widget_webview, false, &mut widget_shown);
                    engine.shutdown();
                    tray.take();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::ShowWindow => {
                    widget_dismissed = false;
                    was_minimized = false;
                    set_widget_shown(&widget_window, &widget_webview, false, &mut widget_shown);
                    main_window.set_visible(true);
                    main_window.set_minimized(false);
                    main_window.set_focus();
                    suppress_native_caption_buttons(&main_window);
                }
                UserEvent::DismissWidget => {
                    widget_dismissed = true;
                    set_widget_shown(&widget_window, &widget_webview, false, &mut widget_shown);
                }
                UserEvent::ToggleMiniWidget => {
                    let new_enabled = {
                        let mut guard = config.write().unwrap_or_else(|e| e.into_inner());
                        guard.show_mini_widget = !guard.show_mini_widget;
                        let _ = guard.save();
                        guard.show_mini_widget
                    };
                    widget_dismissed = !new_enabled;
                    let is_hidden_or_min = was_minimized || !main_window.is_visible();
                    if is_hidden_or_min {
                        set_widget_shown(
                            &widget_window,
                            &widget_webview,
                            new_enabled,
                            &mut widget_shown,
                        );
                    }
                    engine.push_toast(
                        if new_enabled {
                            "Мини-виджет статистики справа внизу включён"
                        } else {
                            "Мини-виджет статистики отключён"
                        },
                        false,
                    );
                }
                UserEvent::SyncTrayTooltip => {
                    if let Some(t) = tray.as_ref() {
                        let snap = engine.snapshot();
                        let active_count = snap
                            .torrents
                            .iter()
                            .filter(|item| {
                                matches!(
                                    item.status,
                                    TorrentStatusKind::Downloading
                                        | TorrentStatusKind::Seeding
                                        | TorrentStatusKind::Initializing
                                )
                            })
                            .count();
                        let down = fmt_speed_short(snap.total_download_bps);
                        let up = fmt_speed_short(snap.total_upload_bps);
                        let tip = if active_count > 0 {
                            format!("Aether — ↓ {down} · ↑ {up} (Активно: {active_count})")
                        } else {
                            "Aether — Эфир свободен (0 Б/с)".to_string()
                        };
                        t.update_tooltip(&tip);
                    }
                }
                UserEvent::Resize(dir) => {
                    if !main_window.is_maximized() {
                        let _ = main_window.drag_resize_window(dir);
                    }
                }
                UserEvent::ApplyThemeAndGlass => {
                    let cfg = config.read().unwrap_or_else(|e| e.into_inner()).clone();
                    apply_window_effects(&main_window, &cfg, true);
                    apply_window_effects(&widget_window, &cfg, false);
                    if let Some(t) = tray.as_mut() {
                        t.update_theme_icon(&cfg.theme);
                    }
                }
                UserEvent::ToggleGamingMode => {
                    let (new_profile, dl, ul) = {
                        let mut guard = config.write().unwrap_or_else(|e| e.into_inner());
                        guard.speed_profile = if guard.speed_profile == "gaming" {
                            "unlimited".to_string()
                        } else {
                            "gaming".to_string()
                        };
                        let _ = guard.save();
                        let (dl, ul) = guard.effective_limits_bps();
                        (guard.speed_profile.clone(), dl, ul)
                    };
                    engine.send(EngineCommand::SetSpeedLimits {
                        download_bps: dl,
                        upload_bps: ul,
                    });
                    if new_profile == "gaming" {
                        engine.push_toast(
                            "Игровой режим включён (лимит скорости для стабильного пинга)",
                            false,
                        );
                    } else {
                        engine.push_toast("Игровой режим выключен — ограничения сняты", false);
                    }
                }
                UserEvent::PauseAll => {
                    engine.send(EngineCommand::PauseAll);
                }
                UserEvent::ResumeAll => {
                    engine.send(EngineCommand::ResumeAll);
                }
                UserEvent::SetDropOverlay(visible) => {
                    if visible != drop_overlay_shown {
                        drop_overlay_shown = visible;
                        let js = if visible {
                            "window.__setDropOverlay && window.__setDropOverlay(true);"
                        } else {
                            "window.__setDropOverlay && window.__setDropOverlay(false);"
                        };
                        let _ = main_webview.evaluate_script(js);
                    }
                }
            },
            _ => {}
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_main_close(
    main_window: &Window,
    widget_window: &Window,
    widget_webview: &WebView,
    engine: &EngineHandle,
    config: &Arc<RwLock<AppConfig>>,
    tray: &mut Option<SystemTray>,
    tray_hint_shown: &mut bool,
    widget_shown: &mut bool,
    widget_dismissed: &mut bool,
    control_flow: &mut ControlFlow,
) {
    let (close_to_tray, show_mini_widget) = {
        let guard = config.read().unwrap_or_else(|e| e.into_inner());
        (guard.close_to_tray, guard.show_mini_widget)
    };
    if close_to_tray {
        main_window.set_visible(false);
        *widget_dismissed = false;
        if show_mini_widget {
            set_widget_shown(widget_window, widget_webview, true, widget_shown);
        }
        if !*tray_hint_shown {
            *tray_hint_shown = true;
            if let Some(t) = tray.as_ref() {
                t.show_balloon(
                    "Aether работает в фоне",
                    "Загрузки продолжаются. Нажмите на значок в трее, чтобы открыть окно.",
                );
            }
        }
    } else {
        set_widget_shown(widget_window, widget_webview, false, widget_shown);
        engine.shutdown();
        tray.take();
        *control_flow = ControlFlow::Exit;
    }
}

fn set_widget_shown(
    widget_window: &Window,
    widget_webview: &WebView,
    shown: bool,
    current_shown: &mut bool,
) {
    if shown {
        if !*current_shown {
            position_widget_bottom_right(widget_window);
        }
        #[cfg(target_os = "windows")]
        if let Some(hwnd) = win32_hwnd(widget_window) {
            // SAFETY: Shows the corner HUD window without stealing focus from the foreground app.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
                );
            }
        }
        #[cfg(not(target_os = "windows"))]
        widget_window.set_visible(true);

        if !*current_shown {
            *current_shown = true;
            let _ = widget_webview.evaluate_script(
                "window.__setWidgetActive && window.__setWidgetActive(true);",
            );
        }
    } else {
        widget_window.set_visible(false);
        if *current_shown {
            *current_shown = false;
            let _ = widget_webview.evaluate_script(
                "window.__setWidgetActive && window.__setWidgetActive(false);",
            );
        }
    }
}

fn position_widget_bottom_right(widget_window: &Window) {
    #[cfg(target_os = "windows")]
    {
        let mut rect = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: Queries primary monitor work area (excludes Windows taskbar).
        let ok = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
                windows_sys::Win32::UI::WindowsAndMessaging::SPI_GETWORKAREA,
                0,
                (&raw mut rect).cast(),
                0,
            )
        };
        if ok != 0 {
            let size = widget_window.outer_size();
            let margin = (14.0 * widget_window.scale_factor()).round() as i32;
            let x = (rect.right - size.width as i32 - margin).max(rect.left + margin);
            let y = (rect.bottom - size.height as i32 - margin).max(rect.top + margin);
            widget_window.set_outer_position(PhysicalPosition::new(x, y));
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = PhysicalPosition::new(0, 0);
}

fn parse_resize_direction(s: &str) -> Option<ResizeDirection> {
    match s {
        "North" => Some(ResizeDirection::North),
        "South" => Some(ResizeDirection::South),
        "East" => Some(ResizeDirection::East),
        "West" => Some(ResizeDirection::West),
        "NorthEast" => Some(ResizeDirection::NorthEast),
        "NorthWest" => Some(ResizeDirection::NorthWest),
        "SouthEast" => Some(ResizeDirection::SouthEast),
        "SouthWest" => Some(ResizeDirection::SouthWest),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
fn win32_hwnd(window: &Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => {
            Some(win32.hwnd.get() as windows_sys::Win32::Foundation::HWND)
        }
        _ => None,
    }
}

/// Suppresses native Win32 caption glyphs (`— □ ✕`) that Windows DWM otherwise paints
/// underneath WebView2 custom titlebar buttons on undecorated `tao` windows.
fn suppress_native_caption_buttons(window: &Window) {
    #[cfg(target_os = "windows")]
    if let Some(hwnd) = win32_hwnd(window) {
        use windows_sys::Win32::UI::{
            Controls::{
                SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWCAPTION,
                WTNCA_NODRAWICON, WTNCA_NOMIRRORHELP, WTNCA_NOSYSMENU,
            },
            WindowsAndMessaging::{
                GWL_STYLE, GetWindowLongW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, WS_SYSMENU,
            },
        };

        let mask = WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON | WTNCA_NOSYSMENU | WTNCA_NOMIRRORHELP;
        let opts = WTA_OPTIONS {
            dwFlags: mask,
            dwMask: mask,
        };
        // SAFETY: `hwnd` is a valid top-level Win32 window and `opts` is a stack `WTA_OPTIONS`.
        unsafe {
            let _ = SetWindowThemeAttribute(
                hwnd,
                WTA_NONCLIENT,
                (&raw const opts).cast(),
                std::mem::size_of::<WTA_OPTIONS>() as u32,
            );
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if (style & WS_SYSMENU) != 0 {
                SetWindowLongW(hwnd, GWL_STYLE, (style & !WS_SYSMENU) as i32);
                let _ = SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
}

#[cfg(target_os = "windows")]
fn set_dwm_attr(hwnd: windows_sys::Win32::Foundation::HWND, attr: u32, value: i32) {
    // SAFETY: `hwnd` is a valid top-level Win32 window handle from `tao::window::Window`.
    unsafe {
        let _ = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            attr,
            (&raw const value).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

fn set_window_corner_preference(window: &Window, maximized: bool) {
    #[cfg(target_os = "windows")]
    if let Some(hwnd) = win32_hwnd(window) {
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWCP_DONOTROUND: i32 = 1;
        const DWMWCP_ROUND: i32 = 2;
        set_dwm_attr(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            if maximized {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            },
        );
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (window, maximized);
}

fn apply_window_effects(window: &Window, config: &AppConfig, set_taskbar_icon: bool) {
    suppress_native_caption_buttons(window);
    window.set_background_color(Some(if config.glass_effect {
        (0, 0, 0, 0)
    } else {
        config.theme_solid_bg()
    }));
    if set_taskbar_icon {
        window.set_window_icon(icon::build_tao_icon(&config.theme).ok());
    }

    #[cfg(target_os = "windows")]
    {
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        const DWMSBT_NONE: i32 = 1;
        const DWMSBT_TRANSIENTWINDOW: i32 = 3;

        let is_dark = config.is_dark_theme();
        set_window_corner_preference(window, window.is_maximized());

        if let Some(hwnd) = win32_hwnd(window) {
            set_dwm_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(is_dark));

            let margins = if config.glass_effect {
                windows_sys::Win32::UI::Controls::MARGINS {
                    cxLeftWidth: -1,
                    cxRightWidth: -1,
                    cyTopHeight: -1,
                    cyBottomHeight: -1,
                }
            } else {
                windows_sys::Win32::UI::Controls::MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 0,
                }
            };
            // SAFETY: Extends or clears DWM client frame across whole HWND so resize never reveals white GDI tiles.
            unsafe {
                let _ = windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(
                    hwnd, &margins,
                );
            }
        }

        if config.glass_effect {
            let _ = window_vibrancy::apply_mica(window, Some(is_dark));
            if let Some(hwnd) = win32_hwnd(window) {
                set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW);
            }
        } else {
            if let Some(hwnd) = win32_hwnd(window) {
                set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
            }
            let _ = window_vibrancy::clear_mica(window);
        }
    }
}
