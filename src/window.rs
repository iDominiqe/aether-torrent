use std::sync::{Arc, RwLock};

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopProxy},
    window::{Icon, ResizeDirection, Window, WindowBuilder},
};
use wry::{DragDropEvent, WebViewBuilder};

use crate::{
    config::AppConfig,
    engine::{EngineCommand, EngineHandle},
};

#[cfg(target_os = "windows")]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Custom events routed from the WebView IPC / HTTP server to the native `tao` window loop.
#[derive(Debug, Clone)]
pub enum UserEvent {
    DragWindow,
    Minimize,
    ToggleMaximize,
    Close,
    Resize(ResizeDirection),
    ApplyGlass,
    SetDropOverlay(bool),
}

pub fn run_gui(
    event_loop: EventLoop<UserEvent>,
    port: u16,
    engine: EngineHandle,
    config: Arc<RwLock<AppConfig>>,
) -> anyhow::Result<()> {
    let icon = build_window_icon()?;
    let window = WindowBuilder::new()
        .with_title("Ferrite Torrent")
        .with_inner_size(LogicalSize::new(1240.0, 780.0))
        .with_min_inner_size(LogicalSize::new(940.0, 600.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_window_icon(Some(icon))
        .build(&event_loop)?;

    {
        let cfg = config.read().unwrap_or_else(|e| e.into_inner());
        apply_window_effects(&window, &cfg);
    }

    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();
    let ipc_proxy = proxy.clone();
    let dnd_proxy = proxy.clone();
    let dnd_engine = engine.clone();

    let url = format!("http://127.0.0.1:{port}/");
    let webview = WebViewBuilder::new()
        .with_transparent(true)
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

    let mut drop_overlay_shown = false;
    let mut was_maximized = window.is_maximized();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                engine.shutdown();
                *control_flow = ControlFlow::Exit;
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
                UserEvent::Close => {
                    engine.shutdown();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::Resize(dir) => {
                    if !window.is_maximized() {
                        let _ = window.drag_resize_window(dir);
                    }
                }
                UserEvent::ApplyGlass => {
                    let cfg = config.read().unwrap_or_else(|e| e.into_inner());
                    apply_window_effects(&window, &cfg);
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
    // SAFETY: `hwnd` is a valid top-level Win32 window handle from `tao::window::Window`
    // and `value` is a 4-byte integer attribute value.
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
    #[cfg(target_os = "windows")]
    {
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        const DWMSBT_NONE: i32 = 1;
        const DWMSBT_TRANSIENTWINDOW: i32 = 3;

        // Clear legacy SetWindowCompositionAttribute Acrylic so dragging never stutters on Win10/11.
        let _ = window_vibrancy::clear_acrylic(window);
        set_window_corner_preference(window, window.is_maximized());

        if let Some(hwnd) = win32_hwnd(window) {
            set_dwm_attr(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                i32::from(config.dark_mode),
            );
        }

        if config.glass_effect {
            let _ = window_vibrancy::apply_mica(window, Some(config.dark_mode));
            if let Some(hwnd) = win32_hwnd(window) {
                // Upgrade to Windows 11 22H2+ hardware Desktop Acrylic (lag-free DWM backdrop).
                set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW);
            }
        } else {
            if let Some(hwnd) = win32_hwnd(window) {
                set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
            }
            let _ = window_vibrancy::clear_mica(window);
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, config);
    }
}

fn build_window_icon() -> anyhow::Result<Icon> {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / (size - 1) as f32;
            let fy = y as f32 / (size - 1) as f32;

            let cx = (fx - 0.5).abs();
            let cy = (fy - 0.5).abs();
            let half = 0.44;
            let radius = 0.16;
            let dx = (cx - (half - radius)).max(0.0);
            let dy = (cy - (half - radius)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - radius;

            if dist <= 0.0 {
                let t = (fx * 0.55 + fy * 0.45).clamp(0.0, 1.0);
                let mut r = (14.0 + t * 42.0) as u8;
                let mut g = (116.0 + t * 76.0) as u8;
                let mut b = (224.0 + t * 28.0) as u8;

                let in_stem = (fx - 0.5).abs() <= 0.085 && (0.24..=0.56).contains(&fy);
                let in_head = (0.48..=0.72).contains(&fy) && (fx - 0.5).abs() <= (0.72 - fy) * 0.95;
                let in_bar = (fx - 0.5).abs() <= 0.24 && (0.76..=0.82).contains(&fy);

                if in_stem || in_head || in_bar {
                    r = 248;
                    g = 252;
                    b = 255;
                }

                let idx = (y * size + x) * 4;
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;
            }
        }
    }

    Ok(Icon::from_rgba(rgba, size as u32, size as u32)?)
}
