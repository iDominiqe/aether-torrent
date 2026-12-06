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
    platform::run_return::EventLoopExtRunReturn,
    window::{ResizeDirection, Window, WindowBuilder},
};
use wry::{DragDropEvent, WebContext, WebView, WebViewBuilder};

use crate::{
    config::AppConfig,
    engine::{EngineCommand, EngineHandle},
    icon,
    models::TorrentStatusKind,
    tray::{SystemTray, fmt_speed_short},
    updater::{self, InstallPhase, PreparedInstaller},
};

/// Custom events routed from the WebView IPC / HTTP server / Tray to the native `tao` window loop.
#[derive(Debug)]
pub enum UserEvent {
    DragWindow,
    DragWidget,
    Minimize,
    ToggleMaximize,
    Close,
    QuitApp,
    UpdateReady(PreparedInstaller),
    UpdatesChecked(Option<String>),
    ShowWindow,
    DismissWidget,
    ToggleMiniWidget,
    SetIslandExpanded(bool),
    CycleWidgetStyle,
    SyncTrayTooltip,
    Resize(ResizeDirection),
    ApplyThemeAndGlass,
    ToggleGamingMode,
    PauseAll,
    ResumeAll,
    SetDropOverlay(bool),
}

pub fn run_gui(
    mut event_loop: EventLoop<UserEvent>,
    port: u16,
    engine: EngineHandle,
    config: Arc<RwLock<AppConfig>>,
    runtime: tokio::runtime::Handle,
) -> anyhow::Result<Option<PreparedInstaller>> {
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
        .with_min_inner_size(LogicalSize::new(780.0, 520.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_background_color(initial_bg)
        .with_window_icon(initial_icon)
        .build(&event_loop)?;

    clamp_and_center_main_window(&main_window);
    suppress_native_caption_buttons(&main_window);
    apply_main_window_effects(&main_window, &initial_cfg);

    let webview_data_dir = crate::config::webview_data_dir();
    if let Some(dir) = webview_data_dir.as_deref() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut web_context = WebContext::new(webview_data_dir);

    let (w_init, h_init) = widget_logical_size(&initial_cfg.widget_style, false);
    let widget_builder = WindowBuilder::new()
        .with_title("Aether HUD")
        .with_inner_size(LogicalSize::new(w_init, h_init))
        .with_resizable(false)
        .with_maximizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_visible(false)
        .with_background_color((0, 0, 0, 0));

    #[cfg(target_os = "windows")]
    let widget_builder = widget_builder
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false);

    let widget_window = widget_builder.build(&event_loop)?;
    apply_widget_effects(&widget_window, &initial_cfg);
    position_widget(&widget_window, &initial_cfg.widget_style);

    let proxy: EventLoopProxy<UserEvent> = event_loop.create_proxy();
    let ipc_proxy = proxy.clone();
    let dnd_proxy = proxy.clone();
    let dnd_engine = engine.clone();

    let url = format!("http://127.0.0.1:{port}/");
    let ipc_url = url.clone();
    let main_webview = WebViewBuilder::new_with_web_context(&mut web_context)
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
                    if let Some(request) = msg.strip_prefix("install_update:")
                        && req.uri().to_string() == ipc_url
                        && let Some((attempt, version)) = request.split_once(':')
                        && let Ok(attempt) = attempt.parse()
                        && version.len() <= 64
                        && updater::begin_install(attempt)
                    {
                        let proxy = ipc_proxy.clone();
                        let version = version.to_owned();
                        runtime.spawn(async move {
                            match updater::prepare_update(&version).await {
                                Ok(installer) => {
                                    updater::set_install_status(InstallPhase::Ready);
                                    let _ = proxy.send_event(UserEvent::UpdateReady(installer));
                                }
                                Err(err) => {
                                    tracing::warn!(error = %err, "Aether update was not staged");
                                    updater::set_install_status(InstallPhase::Failed);
                                }
                            }
                        });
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
                                .unwrap_or("file");
                            dnd_engine.push_toast(
                                format!("«{fname}» is not a .torrent file"),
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
    let widget_webview = WebViewBuilder::new_with_web_context(&mut web_context)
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
            "widget_expand" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::SetIslandExpanded(true));
            }
            "widget_collapse" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::SetIslandExpanded(false));
            }
            "widget_cycle_style" => {
                let _ = widget_ipc_proxy.send_event(UserEvent::CycleWidgetStyle);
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
    let mut island_expanded = false;
    let mut last_widget_style = initial_cfg.widget_style;
    let mut tray_hint_shown = false;

    let mut pending_installer = None;
    let mut notified_update = None;
    event_loop.run_return(|event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if window_id == widget_id {
                    widget_dismissed = true;
                    island_expanded = false;
                    set_widget_shown(
                        &widget_window,
                        &widget_webview,
                        false,
                        &mut widget_shown,
                        &last_widget_style,
                    );
                    return;
                }
                if window_id == main_id {
                    handle_main_close(
                        &main_window,
                        &widget_window,
                        &widget_webview,
                        &config,
                        &mut tray,
                        &mut tray_hint_shown,
                        &mut widget_shown,
                        &mut widget_dismissed,
                        &mut island_expanded,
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
                    island_expanded = false;
                    let (show_hud, style) = {
                        let g = config.read().unwrap_or_else(|e| e.into_inner());
                        (g.show_mini_widget, g.widget_style.clone())
                    };
                    if show_hud && !widget_dismissed {
                        set_widget_shown(
                            &widget_window,
                            &widget_webview,
                            true,
                            &mut widget_shown,
                            &style,
                        );
                    }
                } else if !is_min && was_minimized && main_window.is_visible() {
                    was_minimized = false;
                    widget_dismissed = false;
                    island_expanded = false;
                    set_widget_shown(
                        &widget_window,
                        &widget_webview,
                        false,
                        &mut widget_shown,
                        &last_widget_style,
                    );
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
                    island_expanded = false;
                    let (show_hud, style) = {
                        let g = config.read().unwrap_or_else(|e| e.into_inner());
                        (g.show_mini_widget, g.widget_style.clone())
                    };
                    if show_hud && !widget_dismissed {
                        set_widget_shown(
                            &widget_window,
                            &widget_webview,
                            true,
                            &mut widget_shown,
                            &style,
                        );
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
                        &config,
                        &mut tray,
                        &mut tray_hint_shown,
                        &mut widget_shown,
                        &mut widget_dismissed,
                        &mut island_expanded,
                        control_flow,
                    );
                }
                UserEvent::QuitApp => {
                    set_widget_shown(
                        &widget_window,
                        &widget_webview,
                        false,
                        &mut widget_shown,
                        &last_widget_style,
                    );
                    tray.take();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::UpdateReady(installer) => {
                    pending_installer = Some(installer);
                    tray.take();
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::UpdatesChecked(version) => {
                    let _ = main_webview.evaluate_script(
                        "window.__refreshUpdateNotice && window.__refreshUpdateNotice();",
                    );
                    if let Some(version) = version
                        && notified_update.as_ref() != Some(&version)
                    {
                        notified_update = Some(version.clone());
                        if let Some(tray) = tray.as_ref()
                            && (!main_window.is_visible() || main_window.is_minimized())
                        {
                            let config = config.read().unwrap_or_else(|e| e.into_inner());
                            let message = match config.language.as_str() {
                                "ru" => format!("Доступна Aether v{version}"),
                                "fr" => format!("Aether v{version} est disponible"),
                                _ => format!("Aether v{version} is available"),
                            };
                            tray.show_balloon("Aether", &message);
                        }
                    }
                }
                UserEvent::ShowWindow => {
                    widget_dismissed = false;
                    was_minimized = false;
                    island_expanded = false;
                    set_widget_shown(
                        &widget_window,
                        &widget_webview,
                        false,
                        &mut widget_shown,
                        &last_widget_style,
                    );
                    main_window.set_visible(true);
                    main_window.set_minimized(false);
                    main_window.set_focus();
                    suppress_native_caption_buttons(&main_window);
                }
                UserEvent::DismissWidget => {
                    widget_dismissed = true;
                    island_expanded = false;
                    set_widget_shown(
                        &widget_window,
                        &widget_webview,
                        false,
                        &mut widget_shown,
                        &last_widget_style,
                    );
                }
                UserEvent::ToggleMiniWidget => {
                    let (new_enabled, style) = {
                        let mut guard = config.write().unwrap_or_else(|e| e.into_inner());
                        guard.show_mini_widget = !guard.show_mini_widget;
                        let _ = guard.save();
                        (guard.show_mini_widget, guard.widget_style.clone())
                    };
                    widget_dismissed = !new_enabled;
                    island_expanded = false;
                    let is_hidden_or_min = was_minimized || !main_window.is_visible();
                    if is_hidden_or_min {
                        set_widget_shown(
                            &widget_window,
                            &widget_webview,
                            new_enabled,
                            &mut widget_shown,
                            &style,
                        );
                    }
                }
                UserEvent::SetIslandExpanded(expanded) => {
                    let style = config
                        .read()
                        .unwrap_or_else(|e| e.into_inner())
                        .widget_style
                        .clone();
                    if style == "island" && island_expanded != expanded {
                        island_expanded = expanded;
                        resize_island_preserving_center(&widget_window, expanded);
                    }
                }
                UserEvent::CycleWidgetStyle => {
                    let (cfg, next_style) = {
                        let mut guard = config.write().unwrap_or_else(|e| e.into_inner());
                        let next = match guard.widget_style.as_str() {
                            "island" => "corner_card",
                            "corner_card" => "cyber_bar",
                            "cyber_bar" => "orb",
                            _ => "island",
                        };
                        guard.widget_style = next.to_string();
                        guard.show_mini_widget = true;
                        let _ = guard.save();
                        (guard.clone(), guard.widget_style.clone())
                    };
                    last_widget_style = next_style.clone();
                    island_expanded = false;
                    widget_dismissed = false;
                    apply_widget_effects(&widget_window, &cfg);
                    let (w, h) = widget_logical_size(&next_style, false);
                    widget_window.set_inner_size(LogicalSize::new(w, h));
                    position_widget(&widget_window, &next_style);
                    let js = format!(
                        "window.__setWidgetStyle && window.__setWidgetStyle(\"{next_style}\");"
                    );
                    let _ = widget_webview.evaluate_script(&js);
                }
                UserEvent::SyncTrayTooltip => {
                    if let Some(t) = tray.as_ref() {
                        let lang = config
                            .read()
                            .unwrap_or_else(|e| e.into_inner())
                            .language
                            .clone();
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
                        let down = fmt_speed_short(snap.total_download_bps, &lang);
                        let up = fmt_speed_short(snap.total_upload_bps, &lang);
                        let tip = match (lang.as_str(), active_count > 0) {
                            ("ru", true) => {
                                format!("Aether — ↓ {down} · ↑ {up} (Активно: {active_count})")
                            }
                            ("ru", false) => "Aether — Эфир свободен (0 Б/с)".to_string(),
                            ("fr", true) => {
                                format!("Aether — ↓ {down} · ↑ {up} (Actifs : {active_count})")
                            }
                            ("fr", false) => "Aether — En attente (0 o/s)".to_string(),
                            (_, true) => {
                                format!("Aether — ↓ {down} · ↑ {up} (Active: {active_count})")
                            }
                            (_, false) => "Aether — Idle (0 B/s)".to_string(),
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
                    apply_main_window_effects(&main_window, &cfg);
                    apply_widget_effects(&widget_window, &cfg);
                    if cfg.widget_style != last_widget_style {
                        last_widget_style = cfg.widget_style.clone();
                        island_expanded = false;
                        let (w, h) = widget_logical_size(&cfg.widget_style, false);
                        widget_window.set_inner_size(LogicalSize::new(w, h));
                        position_widget(&widget_window, &cfg.widget_style);
                    }
                    if let Some(t) = tray.as_mut() {
                        t.update_theme_icon(&cfg.theme);
                    }
                }
                UserEvent::ToggleGamingMode => {
                    let (new_profile, lang, dl, ul) = {
                        let mut guard = config.write().unwrap_or_else(|e| e.into_inner());
                        guard.speed_profile = if guard.speed_profile == "gaming" {
                            "unlimited".to_string()
                        } else {
                            "gaming".to_string()
                        };
                        let _ = guard.save();
                        let (dl, ul) = guard.effective_limits_bps();
                        (guard.speed_profile.clone(), guard.language.clone(), dl, ul)
                    };
                    engine.send(EngineCommand::SetSpeedLimits {
                        download_bps: dl,
                        upload_bps: ul,
                    });
                    let msg = match (lang.as_str(), new_profile == "gaming") {
                        ("ru", true) => "Игровой режим включён (лимит скорости для стабильного пинга)",
                        ("ru", false) => "Игровой режим выключен — ограничения сняты",
                        ("fr", true) => "Mode Jeu activé (limitation de bande passante pour ping stable)",
                        ("fr", false) => "Mode Jeu désactivé — limites supprimées",
                        (_, true) => "Gaming Mode enabled (low-ping bandwidth cap active)",
                        (_, false) => "Gaming Mode disabled — speed limits cleared",
                    };
                    engine.push_toast(msg, false);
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
    Ok(pending_installer)
}

#[allow(clippy::too_many_arguments)]
fn handle_main_close(
    main_window: &Window,
    widget_window: &Window,
    widget_webview: &WebView,
    config: &Arc<RwLock<AppConfig>>,
    tray: &mut Option<SystemTray>,
    tray_hint_shown: &mut bool,
    widget_shown: &mut bool,
    widget_dismissed: &mut bool,
    island_expanded: &mut bool,
    control_flow: &mut ControlFlow,
) {
    let (close_to_tray, show_mini_widget, style, lang) = {
        let guard = config.read().unwrap_or_else(|e| e.into_inner());
        (
            guard.close_to_tray,
            guard.show_mini_widget,
            guard.widget_style.clone(),
            guard.language.clone(),
        )
    };
    if close_to_tray {
        main_window.set_visible(false);
        *widget_dismissed = false;
        *island_expanded = false;
        if show_mini_widget {
            set_widget_shown(widget_window, widget_webview, true, widget_shown, &style);
        }
        if !*tray_hint_shown {
            *tray_hint_shown = true;
            if let Some(t) = tray.as_ref() {
                let (title, body) = match lang.as_str() {
                    "ru" => (
                        "Aether работает в фоне",
                        "Загрузки продолжаются. Нажмите на значок в трее, чтобы открыть окно.",
                    ),
                    "fr" => (
                        "Aether fonctionne en arrière-plan",
                        "Les téléchargements continuent. Cliquez sur l'icône pour rouvrir.",
                    ),
                    _ => (
                        "Aether is running in background",
                        "Transfers continue smoothly. Click the tray icon to restore.",
                    ),
                };
                t.show_balloon(title, body);
            }
        }
    } else {
        set_widget_shown(widget_window, widget_webview, false, widget_shown, &style);
        tray.take();
        *control_flow = ControlFlow::Exit;
    }
}

fn widget_logical_size(style: &str, expanded: bool) -> (f64, f64) {
    match style {
        "island" => {
            if expanded {
                (368.0, 120.0)
            } else {
                (248.0, 42.0)
            }
        }
        "cyber_bar" => (296.0, 44.0),
        "orb" => (96.0, 96.0),
        _ => (312.0, 118.0), // "corner_card"
    }
}

fn set_widget_shown(
    widget_window: &Window,
    widget_webview: &WebView,
    shown: bool,
    current_shown: &mut bool,
    style: &str,
) {
    if shown {
        let (w, h) = widget_logical_size(style, false);
        widget_window.set_inner_size(LogicalSize::new(w, h));
        if !*current_shown {
            position_widget(widget_window, style);
        }
        #[cfg(target_os = "windows")]
        if let Some(hwnd) = win32_hwnd(widget_window) {
            // SAFETY: Shows widget without stealing foreground focus.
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

fn position_widget(widget_window: &Window, style: &str) {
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
            let scale = widget_window.scale_factor();
            let (x, y) = if style == "island" {
                let top_margin = (10.0 * scale).round() as i32;
                let center_x = (rect.left + rect.right) / 2;
                (
                    (center_x - size.width as i32 / 2).max(rect.left + 8),
                    rect.top + top_margin,
                )
            } else {
                let margin = if style == "orb" {
                    (18.0 * scale).round() as i32
                } else {
                    (14.0 * scale).round() as i32
                };
                (
                    (rect.right - size.width as i32 - margin).max(rect.left + margin),
                    (rect.bottom - size.height as i32 - margin).max(rect.top + margin),
                )
            };
            widget_window.set_outer_position(PhysicalPosition::new(x, y));
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (PhysicalPosition::new(0, 0), style);
}

fn resize_island_preserving_center(widget_window: &Window, expanded: bool) {
    let old_pos = widget_window.outer_position().ok();
    let old_size = widget_window.outer_size();
    let (w, h) = widget_logical_size("island", expanded);
    widget_window.set_inner_size(LogicalSize::new(w, h));
    let new_size = widget_window.outer_size();

    if let Some(pos) = old_pos {
        let center_x = pos.x + (old_size.width as i32) / 2;
        let new_x = center_x - (new_size.width as i32) / 2;
        widget_window.set_outer_position(PhysicalPosition::new(new_x.max(4), pos.y));
    }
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

/// Suppresses native Win32 caption glyphs (`— □ ✕`) underneath WebView2 custom titlebar buttons.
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

fn clamp_and_center_main_window(window: &Window) {
    let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) else {
        return;
    };
    let scale = monitor.scale_factor().max(1.0);
    let m_logical = monitor.size().to_logical::<f64>(scale);
    let target_w = (m_logical.width * 0.90).clamp(780.0, 1240.0);
    let target_h = (m_logical.height * 0.88).clamp(520.0, 780.0);
    if target_w < 1240.0 || target_h < 780.0 {
        window.set_inner_size(LogicalSize::new(target_w, target_h));
    }
    let m_pos = monitor.position();
    let m_size = monitor.size();
    let w_size = window.outer_size();
    let x = m_pos.x + (m_size.width as i32 - w_size.width as i32) / 2;
    let y = m_pos.y + (m_size.height as i32 - w_size.height as i32) / 2;
    window.set_outer_position(PhysicalPosition::new(x.max(0), y.max(0)));
}

#[cfg(target_os = "windows")]
fn apply_glass_or_fallback(window: &Window, config: &AppConfig, is_dark: bool, transparent_widget: bool) {
    if window_vibrancy::apply_mica(window, Some(is_dark)).is_ok() {
        if let Some(hwnd) = win32_hwnd(window) {
            const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
            const DWMSBT_TRANSIENTWINDOW: i32 = 3;
            set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW);
        }
        return;
    }
    let (r, g, b, _) = config.theme_solid_bg();
    if window_vibrancy::apply_acrylic(window, Some((r, g, b, 224))).is_ok() {
        return;
    }
    if !transparent_widget {
        window.set_background_color(Some(config.theme_solid_bg()));
    }
}

fn apply_main_window_effects(window: &Window, config: &AppConfig) {
    suppress_native_caption_buttons(window);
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
            // SAFETY: Extends DWM frame into client area across full HWND so resizing shows zero white tiles.
            unsafe {
                let _ = windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(
                    hwnd, &margins,
                );
            }
        }

        if config.glass_effect {
            apply_glass_or_fallback(window, config, is_dark, false);
        } else {
            if let Some(hwnd) = win32_hwnd(window) {
                set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
            }
            let _ = window_vibrancy::clear_mica(window);
            let _ = window_vibrancy::clear_acrylic(window);
        }
    }
}

fn apply_widget_effects(widget_window: &Window, config: &AppConfig) {
    suppress_native_caption_buttons(widget_window);
    let shaped = matches!(config.widget_style.as_str(), "island" | "orb");
    widget_window.set_background_color(Some((0, 0, 0, 0)));

    #[cfg(target_os = "windows")]
    if let Some(hwnd) = win32_hwnd(widget_window) {
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
        const DWMWCP_DONOTROUND: i32 = 1;
        const DWMWCP_ROUND: i32 = 2;
        const DWMSBT_NONE: i32 = 1;

        let is_dark = config.is_dark_theme();
        set_dwm_attr(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(is_dark));

        let margins = windows_sys::Win32::UI::Controls::MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        // SAFETY: Keeps widget HWND layered with full alpha transparency for arbitrary pill/circle CSS shapes.
        unsafe {
            let _ =
                windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea(hwnd, &margins);
        }

        if shaped {
            set_dwm_attr(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND);
            set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
            let _ = window_vibrancy::clear_mica(widget_window);
            let _ = window_vibrancy::clear_acrylic(widget_window);
        } else {
            set_dwm_attr(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
            if config.glass_effect {
                apply_glass_or_fallback(widget_window, config, is_dark, true);
            } else {
                set_dwm_attr(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE);
                let _ = window_vibrancy::clear_mica(widget_window);
                let _ = window_vibrancy::clear_acrylic(widget_window);
            }
        }
    }
}
