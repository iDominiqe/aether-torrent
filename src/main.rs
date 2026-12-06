#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used)]

mod config;
mod engine;
mod error;
mod geoip;
mod icon;
mod models;
mod server;
mod tray;
mod updater;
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
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(4)
        .thread_name("aether-rt")
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Не удалось запустить Tokio runtime: {err}");
            return;
        }
    };

    if try_activate_existing_instance(&runtime, &cli_args) {
        runtime.shutdown_timeout(Duration::from_millis(300));
        return;
    }

    let config = AppConfig::load();
    let config_arc = Arc::new(RwLock::new(config.clone()));

    let engine = EngineHandle::start(&runtime, config);
    enqueue_cli_arguments(&engine, &cli_args);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let port = match server::start_server(&runtime, engine.clone(), Arc::clone(&config_arc), proxy) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Не удалось запустить локальный интерфейс Aether: {err}");
            return;
        }
    };

    write_instance_port(port);

    if let Err(err) = window::run_gui(event_loop, port, engine.clone(), config_arc) {
        eprintln!("Не удалось запустить окно Aether: {err}");
    }

    remove_instance_port();
    engine.shutdown();
    runtime.shutdown_timeout(Duration::from_secs(2));
}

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
