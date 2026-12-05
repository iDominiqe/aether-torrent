#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used)]

mod app;
mod config;
mod engine;
mod error;
mod geoip;
mod models;
mod theme;
mod ui;

use std::sync::Arc;

use app::FerriteApp;
use config::AppConfig;
use eframe::egui;
use theme::build_app_icon;
use tracing_subscriber::EnvFilter;

fn main() {
    init_logging();

    let config = AppConfig::load();
    let icon = Arc::new(build_app_icon());

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Ferrite Torrent")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([920.0, 600.0])
            .with_transparent(true)
            .with_decorations(false)
            .with_drag_and_drop(true)
            .with_icon(icon),
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "Ferrite Torrent",
        native_options,
        Box::new(move |cc| {
            let app = FerriteApp::new(cc, config.clone())
                .map_err(|e| Box::<dyn std::error::Error + Send + Sync>::from(e.user_message()))?;
            Ok(Box::new(app))
        }),
    ) {
        eprintln!("Не удалось запустить графический интерфейс Ferrite Torrent: {err}");
    }
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
