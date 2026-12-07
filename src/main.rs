#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used)]

mod bandwidth;
mod config;
mod engine;
mod error;
mod geoip;
mod icon;
mod iptv;
mod media_engine;
mod models;
mod server;
mod themes;
mod torrserver;
mod tray;
mod updater;
mod watch;
mod window;

use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};

use config::{AppConfig, instance_port_file};
use engine::{EngineCommand, EngineHandle};
use models::validate_magnet_or_url;
use serde::Serialize;
use tao::event_loop::EventLoopBuilder;
use tracing_subscriber::EnvFilter;
use window::UserEvent;

#[derive(Serialize)]
struct ActivatePayload<'a> {
    args: &'a [String],
}

fn main() {
    init_logging();

    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 4))
        .unwrap_or(2);
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(workers)
        .thread_name("aether-rt")
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Failed to start Tokio runtime: {err}");
            return;
        }
    };

    if try_activate_existing_instance(&runtime, &cli_args) {
        runtime.shutdown_timeout(Duration::from_millis(300));
        return;
    }

    updater::cleanup_update_cache();
    let _ = std::fs::remove_dir_all(config::stream_cache_dir());
    let config = AppConfig::load();
    if config.watch_stream_mode == "torrserver" && torrserver::is_installed() {
        let ts_url = config.torrserver_url.clone();
        runtime.spawn(async move {
            if !torrserver::check_echo(&ts_url).await {
                let _ = torrserver::ensure_installed_and_started(8090).await;
            }
        });
    }
    let config_arc = Arc::new(RwLock::new(config.clone()));

    let engine = EngineHandle::start(&runtime, config);
    enqueue_cli_arguments(&engine, &cli_args);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let port = match server::start_server(&runtime, engine.clone(), Arc::clone(&config_arc), proxy.clone()) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Failed to start embedded Aether server: {err}");
            return;
        }
    };

    runtime.spawn(updater::run_automatic_checks(move |result| {
        let version = result.latest_version.filter(|_| result.update_available);
        proxy.send_event(UserEvent::UpdatesChecked(version)).is_ok()
    }));
    write_instance_port(port);

    let language = config_arc.read().unwrap_or_else(|e| e.into_inner()).language.clone();
    let installer = match window::run_gui(
        event_loop, port, engine.clone(), config_arc, runtime.handle().clone(),
    ) {
        Ok(installer) => installer,
        Err(err) => {
            eprintln!("Failed to launch Aether GUI: {err}");
            show_runtime_prereq_dialog(&err.to_string());
            None
        }
    };

    watch::cleanup_all_temp_streams(&engine);
    torrserver::stop_managed();
    let stopped = runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(20), engine.shutdown()).await
    });
    let _ = std::fs::remove_dir_all(config::stream_cache_dir());
    remove_instance_port();
    runtime.shutdown_timeout(Duration::from_secs(2));
    if let Some(installer) = installer {
        let result = stopped
            .map_err(|_| anyhow::anyhow!("BitTorrent session did not stop in time"))
            .and_then(|()| installer.launch());
        if let Err(err) = result {
            tracing::error!(error = %err, "Could not apply Aether update");
            show_update_launch_error(&language);
        }
    }
}

#[cfg(target_os = "windows")]
fn show_update_launch_error(language: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let message = match language {
        "ru" => "Не удалось начать обновление. Откройте Aether и повторите попытку.",
        "fr" => "La mise à jour n’a pas démarré. Ouvrez Aether et réessayez.",
        _ => "The update could not start. Open Aether and try again.",
    };
    let message: Vec<u16> = message.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = "Aether".encode_utf16().chain([0]).collect();
    // SAFETY: Both strings are alive and NUL-terminated for the duration of the call.
    unsafe { MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

#[cfg(not(target_os = "windows"))]
fn show_update_launch_error(_language: &str) {}

#[cfg(target_os = "windows")]
fn show_runtime_prereq_dialog(error_detail: &str) {
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_ICONWARNING, MB_YESNO, MessageBoxW,
    };

    let title: Vec<u16> = "Aether — Missing System Components"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let msg_text = format!(
        "Aether could not initialize its graphical interface.\n\n\
         Required Windows components:\n\
         • Microsoft Edge WebView2 Runtime\n\
         • Microsoft Visual C++ 2015–2022 Redistributable\n\n\
         Details: {error_detail}\n\n\
         Open the official Microsoft WebView2 Runtime download page now?"
    );
    let body: Vec<u16> = msg_text.encode_utf16().chain(std::iter::once(0)).collect();

    // SAFETY: Displays a standard native Win32 warning MessageBox on GUI init failure.
    let res = unsafe { MessageBoxW(null_mut(), body.as_ptr(), title.as_ptr(), MB_ICONWARNING | MB_YESNO) };
    if res == IDYES {
        let _ = std::process::Command::new("rundll32.exe")
            .args([
                "url.dll,FileProtocolHandler",
                "https://go.microsoft.com/fwlink/p/?LinkId=2124703",
            ])
            .spawn();
    }
}

#[cfg(not(target_os = "windows"))]
fn show_runtime_prereq_dialog(_error_detail: &str) {}

fn try_activate_existing_instance(runtime: &tokio::runtime::Runtime, args: &[String]) -> bool {
    let Some(port_path) = instance_port_file() else {
        return false;
    };
    let Ok(raw) = std::fs::read_to_string(&port_path) else {
        return false;
    };
    let Ok(port) = raw.trim().parse::<u16>() else {
        return false;
    };

    runtime.block_on(async move {
        let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_millis(450))
            .build()
        else {
            return false;
        };
        let url = format!("http://127.0.0.1:{port}/api/instance/activate");
        match client
            .post(url)
            .json(&ActivatePayload { args })
            .send()
            .await
        {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    })
}

fn write_instance_port(port: u16) {
    if let Some(path) = instance_port_file() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, port.to_string());
    }
}

fn remove_instance_port() {
    if let Some(path) = instance_port_file() {
        let _ = std::fs::remove_file(path);
    }
}

fn enqueue_cli_arguments(engine: &EngineHandle, args: &[String]) {
    for arg in args {
        let trimmed = arg.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = PathBuf::from(trimmed);
        if path.exists() && path.is_file() {
            engine.send(EngineCommand::AddTorrentFile {
                path,
                output_folder: None,
                start_paused: false,
            });
        } else if let Ok(url) = validate_magnet_or_url(trimmed) {
            engine.send(EngineCommand::AddMagnetOrUrl {
                url,
                output_folder: None,
                start_paused: false,
            });
        }
    }
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
