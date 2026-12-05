#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used)]

mod config;
mod engine;
mod error;
mod geoip;
mod models;
mod server;
mod updater;
mod window;

use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};

use config::AppConfig;
use engine::{EngineCommand, EngineHandle};
use models::validate_magnet_or_url;
use tao::event_loop::EventLoopBuilder;
use tracing_subscriber::EnvFilter;
use window::UserEvent;

fn main() {
    init_logging();

    let config = AppConfig::load();
    let config_arc = Arc::new(RwLock::new(config.clone()));

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(4)
        .thread_name("ferrite-rt")
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Не удалось запустить Tokio runtime: {err}");
            return;
        }
    };

    let engine = EngineHandle::start(&runtime, config);
    enqueue_cli_arguments(&engine);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let port = match server::start_server(&runtime, engine.clone(), Arc::clone(&config_arc), proxy) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Не удалось запустить локальный интерфейс: {err}");
            return;
        }
    };

    if let Err(err) = window::run_gui(event_loop, port, engine.clone(), config_arc) {
        eprintln!("Не удалось запустить окно Ferrite Torrent: {err}");
    }

    engine.shutdown();
    runtime.shutdown_timeout(Duration::from_secs(2));
}

fn enqueue_cli_arguments(engine: &EngineHandle) {
    for arg in std::env::args().skip(1) {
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
