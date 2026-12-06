use std::sync::{Arc, RwLock};

#[cfg(target_os = "windows")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopProxy},
    window::{ResizeDirection, Window, WindowBuilder},
};
use wry::{DragDropEvent, WebViewBuilder};

use crate::{
    config::AppConfig,
    engine::{EngineCommand, EngineHandle},
    icon,
    tray::SystemTray,
};

/// Custom events routed from the WebView IPC / HTTP server / Tray to the native `tao` window loop.
#[derive(Debug, Clone)]
pub enum UserEvent {
    DragWindow,
    Minimize,
    ToggleMaximize,
    Close,
    QuitApp,
    ShowWindow,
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

    let window = WindowBuilder::new()
        .with_title("Aether")
        .with_inner_size(LogicalSize::new(1240.0, 780.0))
        .with_min_inner_size(LogicalSize::new(940.0, 600.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_background_color(initial_bg)
        .with_window_icon(initial_icon)
        .build(&event_loop)?;

    apply_window_effects(&window, &initial_cfg);

    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();
    let ipc_proxy = proxy.clone();
    let dnd_proxy = proxy.clone();
    let dnd_engine = engine.clone();

    let url = format!("http://127.0.0.1:{port}/");
    let webview = WebViewBuilder::new()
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
        .build(&window)?;

    let mut tray = Some(SystemTray::new(proxy, Arc::clone(&config)));
    let mut drop_overlay_shown = false;
    let mut was_maximized = window.is_maximized();
    let mut tray_hint_shown = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(UserEvent::Close) => {
                let close_to_tray = config
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .close_to_tray;
                if close_to_tray {
                    window.set_visible(false);
                    if !tray_hint_shown {
                        tray_hint_shown = true;
                        if let Some(t) = tray.as_ref() {
                            t.show_balloon(
                                "Aether работает в фоне",
                                "Загрузки продолжаются. Нажмите на значок в трее, чтобы открыть окно.",
                            );
                        }
                    }
                } else {
                    engine.shutdown();
                    tray.take();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                let is_max = window.is_maximized();
                if is_max != was_maximized {
                    was_maximized = is_max;
                    set_window_corner_preference(&window, is_max);
                    let js = if is_max {
                        "window.__setMaximized && window.__setMaximized(true);"
                    } else {
                        "window.__setMaximized && window.__setMaximized(false);"
                    };
                    let _ = webview.evaluate_script(js);
                }
            }
            Event::UserEvent(user_ev) => match user_ev {
                UserEvent::DragWindow => {
                    let _ = window.drag_window();
                }
                UserEvent::Minimize => {
                    window.set_minimized(true);
                }
                UserEvent::ToggleMaximize => {
                    window.set_maximized(!window.is_maximized());
                }
                UserEvent::Close => {}
                UserEvent::QuitApp => {
                    engine.shutdown();
                    tray.take();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::ShowWindow => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                }
                UserEvent::Resize(dir) => {
                    if !window.is_maximized() {
                        let _ = window.drag_resize_window(dir);
                    }
                }
                UserEvent::ApplyThemeAndGlass => {
                    let cfg = config.read().unwrap_or_else(|e| e.into_inner()).clone();
                    apply_window_effects(&window, &cfg);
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
                        let _ = webview.evaluate_script(js);
                    }
                }
            },
            _ => {}
        }
    });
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

fn apply_window_effects(window: &Window, config: &AppConfig) {
    window.set_background_color(Some(if config.glass_effect {
        (0, 0, 0, 0)
    } else {
        config.theme_solid_bg()
    }));
    window.set_window_icon(icon::build_tao_icon(&config.theme).ok());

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
