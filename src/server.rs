use std::{
    collections::HashSet,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

use axum::{
    Json, Router,
    extract::{Path as AxumPath, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use tao::event_loop::EventLoopProxy;
use tracing::{info, warn};

use crate::{
    config::AppConfig,
    engine::{EngineCommand, EngineHandle},
    models::{EngineSnapshot, ToastNotification, validate_magnet_or_url},
    updater::{self, UpdateCheckResult},
    window::UserEvent,
};

#[derive(Clone)]
pub struct ServerState {
    pub engine: EngineHandle,
    pub config: Arc<RwLock<AppConfig>>,
    pub proxy: EventLoopProxy<UserEvent>,
}

/// Starts the embedded localhost Axum server and returns the bound port.
pub fn start_server(
    runtime: &tokio::runtime::Runtime,
    engine: EngineHandle,
    config: Arc<RwLock<AppConfig>>,
    proxy: EventLoopProxy<UserEvent>,
) -> anyhow::Result<u16> {
    let state = ServerState {
        engine,
        config,
        proxy,
    };

    let listener = runtime.block_on(async {
        tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await
    })?;
    let port = listener.local_addr()?.port();
    info!(port, "Embedded WebView API server listening");

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/themes.css", get(serve_themes_css))
        .route("/app.js", get(serve_js))
        .route("/hls.min.js", get(serve_hls_js))
        .route("/iptv.js", get(serve_iptv_js))
        .route("/themes.js", get(serve_themes_js))
        .route("/theme-art/{file}", get(serve_theme_art))
        .route("/api/state", get(get_state))
        .route("/api/torrent/add-magnet", post(add_magnet))
        .route("/api/torrent/pick-file", post(pick_torrent_file))
        .route("/api/torrent/paste-magnet", post(paste_magnet))
        .route("/api/torrent/{id}/pause", post(pause_torrent))
        .route("/api/torrent/{id}/resume", post(resume_torrent))
        .route("/api/torrent/{id}/delete", post(delete_torrent))
        .route("/api/torrent/{id}/files", post(update_torrent_files))
        .route("/api/torrent/pause-all", post(pause_all_torrents))
        .route("/api/torrent/resume-all", post(resume_all_torrents))
        .route("/api/bandwidth/reset", post(reset_bandwidth))
        .route("/api/app/quit", post(quit_app))
        .route("/api/instance/activate", post(activate_instance))
        .route("/api/system/open-file", post(open_file))
        .route("/api/system/reveal", post(reveal_file))
        .route("/api/system/open-folder", post(open_folder))
        .route("/api/system/open-url", post(open_url))
        .route("/api/system/copy", post(copy_text))
        .route("/api/system/pick-folder", post(pick_folder))
        .route("/api/config", post(update_config))
        .route("/api/updates/check", get(check_updates))
        .route("/api/updates/install-status", get(update_install_status))
        .route("/api/stream/{id}/{file_id}", get(crate::watch::stream_torrent_file))
        .route("/api/stream/{id}/{file_id}/{_filename}", get(crate::watch::stream_torrent_file))
        .route("/api/watch/search", get(crate::watch::watch_search))
        .route("/api/watch/home", get(crate::watch::watch_home))
        .route("/api/watch/meta", get(crate::watch::watch_meta))
        .route("/api/watch/person", get(crate::watch::watch_person))
        .route("/api/watch/discover", get(crate::watch::watch_discover))
        .route("/api/watch/calendar", get(crate::watch::watch_calendar))
        .route("/api/watch/profile/export", post(crate::watch::watch_profile_export))
        .route("/api/watch/profile/import", post(crate::watch::watch_profile_import))
        .route("/api/iptv/playlists", get(crate::iptv::iptv_playlists).post(crate::iptv::iptv_save_playlist))
        .route("/api/iptv/playlists/delete", post(crate::iptv::iptv_delete_playlist))
        .route("/api/iptv/pick-m3u", post(crate::iptv::iptv_pick_m3u))
        .route("/api/iptv/channels", get(crate::iptv::iptv_channels))
        .route("/api/iptv/epg/match", post(crate::iptv::iptv_epg_match))
        .route("/api/iptv/proxy", get(crate::iptv::iptv_proxy))
        .route("/api/iptv/live", get(crate::iptv::iptv_live))
        .route("/api/watch/torrents", get(crate::watch::watch_torrents))
        .route("/api/watch/balancers", get(crate::watch::watch_balancers))
        .route("/api/watch/lampac-resolve", get(crate::watch::watch_lampac_resolve))
        .route("/api/watch/subtitles", get(crate::watch::watch_subtitles))
        .route("/api/watch/subtitle-vtt", get(crate::watch::watch_subtitle_vtt))
        .route("/api/watch/stream-magnet", post(crate::watch::watch_stream_magnet))
        .route("/api/watch/stream-cleanup", post(crate::watch::watch_stream_cleanup))
        .route("/api/watch/torrserver/status", get(crate::watch::watch_torrserver_status))
        .route("/api/watch/torrserver/start", post(crate::watch::watch_torrserver_start))
        .route("/api/watch/torrserver/stop", post(crate::watch::watch_torrserver_stop))
        .route("/api/watch/engine/status", get(crate::media_engine::watch_engine_status))
        .route("/api/watch/engine/install", post(crate::media_engine::watch_engine_install))
        .route("/api/watch/probe", get(crate::media_engine::watch_probe))
        .route("/api/watch/transcode", get(crate::media_engine::watch_transcode))
        .route("/api/watch/embedded-sub", get(crate::media_engine::watch_embedded_sub))
        .route("/api/watch/play-external", post(crate::watch::watch_play_external))
        .with_state(state);

    runtime.spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            warn!(error = %err, "Embedded API server stopped");
        }
    });

    Ok(port)
}

async fn serve_index() -> Html<&'static str> {
    Html(include_str!("../ui/index.html"))
}

async fn serve_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../ui/styles.css"),
    )
}

async fn serve_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../ui/app.js"),
    )
}

async fn serve_hls_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../ui/hls.min.js"),
    )
}

async fn serve_iptv_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        include_str!("../ui/iptv.js"),
    )
}

async fn serve_themes_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../ui/themes.css"),
    )
}

async fn serve_themes_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        include_str!("../ui/themes.js"),
    )
}

async fn serve_theme_art(AxumPath(file): AxumPath<String>) -> Response {
    let artwork = file
        .strip_suffix(".webp")
        .and_then(crate::themes::theme)
        .and_then(|theme| theme.artwork);

    match artwork {
        Some(bytes) => ([(header::CONTENT_TYPE, "image/webp")], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Serialize)]
struct AppMeta {
    version: &'static str,
    arch: &'static str,
    repo_url: &'static str,
    engine: &'static str,
    ui_stack: &'static str,
    protocols: [&'static str; 7],
}

#[derive(Serialize)]
struct StateResponse {
    snapshot: EngineSnapshot,
    config: AppConfig,
    toasts: Vec<ToastNotification>,
    app: AppMeta,
}

async fn get_state(State(state): State<ServerState>) -> Json<StateResponse> {
    let snapshot = state.engine.snapshot();
    let config = state
        .config
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let toasts = state.engine.drain_toasts();

    Json(StateResponse {
        snapshot,
        config,
        toasts,
        app: AppMeta {
            version: env!("CARGO_PKG_VERSION"),
            arch: if cfg!(target_arch = "x86") {
                "Windows x86 (32-bit)"
            } else {
                "Windows x64 (64-bit)"
            },
            repo_url: "https://github.com/iDominiqe/aether-torrent",
            engine: "librqbit 9.1.0 (Rust / Tokio)",
            ui_stack: "WebView2 + Windows DWM Aether Engine",
            protocols: [
                "uTP (BEP-29)",
                "TCP Dual-Stack",
                "DHT (BEP-5)",
                "PEX (BEP-11)",
                "LSD (BEP-14)",
                "UPnP / NAT",
                "FastResume",
            ],
        },
    })
}

#[derive(Deserialize)]
struct AddMagnetReq {
    url: String,
    output_folder: Option<String>,
    #[serde(default)]
    start_paused: bool,
}

#[derive(Serialize)]
struct ActionResp {
    ok: bool,
    message: Option<String>,
}

impl ActionResp {
    fn success() -> (StatusCode, Json<Self>) {
        (
            StatusCode::OK,
            Json(Self {
                ok: true,
                message: None,
            }),
        )
    }

    fn err(code: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Self>) {
        (
            code,
            Json(Self {
                ok: false,
                message: Some(msg.into()),
            }),
        )
    }
}

async fn add_magnet(
    State(state): State<ServerState>,
    Json(req): Json<AddMagnetReq>,
) -> (StatusCode, Json<ActionResp>) {
    let normalized = match validate_magnet_or_url(&req.url) {
        Ok(u) => u,
        Err(err) => return ActionResp::err(StatusCode::BAD_REQUEST, err.user_message()),
    };

    let output_folder = req
        .output_folder
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    state.engine.send(EngineCommand::AddMagnetOrUrl {
        url: normalized,
        output_folder,
        start_paused: req.start_paused,
    });
    ActionResp::success()
}

async fn pick_torrent_file(State(state): State<ServerState>) -> Json<ActionResp> {
    let picked = tokio::task::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Выберите .torrent файлы")
            .add_filter("Торрент-файлы", &["torrent"])
            .pick_files()
    })
    .await
    .ok()
    .flatten();

    if let Some(paths) = picked
        && !paths.is_empty()
    {
        for path in paths {
            state.engine.send(EngineCommand::AddTorrentFile {
                path,
                output_folder: None,
                start_paused: false,
            });
        }
        return Json(ActionResp {
            ok: true,
            message: None,
        });
    }

    Json(ActionResp {
        ok: false,
        message: None,
    })
}

#[derive(Serialize)]
struct PasteMagnetResp {
    ok: bool,
    normalized: Option<String>,
    error: Option<String>,
}

async fn paste_magnet() -> Json<PasteMagnetResp> {
    let text_res = tokio::task::spawn_blocking(|| {
        let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        cb.get_text().map_err(|e| e.to_string())
    })
    .await;

    let raw = match text_res {
        Ok(Ok(t)) => t,
        Ok(Err(e)) => {
            return Json(PasteMagnetResp {
                ok: false,
                normalized: None,
                error: Some(format!("Не удалось прочитать буфер обмена: {e}")),
            });
        }
        Err(e) => {
            return Json(PasteMagnetResp {
                ok: false,
                normalized: None,
                error: Some(format!("Ошибка потока буфера обмена: {e}")),
            });
        }
    };

    match validate_magnet_or_url(&raw) {
        Ok(normalized) => Json(PasteMagnetResp {
            ok: true,
            normalized: Some(normalized),
            error: None,
        }),
        Err(err) => Json(PasteMagnetResp {
            ok: false,
            normalized: None,
            error: Some(err.user_message()),
        }),
    }
}

async fn pause_torrent(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<usize>,
) -> (StatusCode, Json<ActionResp>) {
    state.engine.send(EngineCommand::Pause(id));
    ActionResp::success()
}

async fn resume_torrent(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<usize>,
) -> (StatusCode, Json<ActionResp>) {
    state.engine.send(EngineCommand::Resume(id));
    ActionResp::success()
}

async fn pause_all_torrents(State(state): State<ServerState>) -> (StatusCode, Json<ActionResp>) {
    state.engine.send(EngineCommand::PauseAll);
    ActionResp::success()
}

async fn resume_all_torrents(State(state): State<ServerState>) -> (StatusCode, Json<ActionResp>) {
    state.engine.send(EngineCommand::ResumeAll);
    ActionResp::success()
}

async fn reset_bandwidth(State(state): State<ServerState>) -> (StatusCode, Json<ActionResp>) {
    state.engine.send(EngineCommand::ResetBandwidthStats);
    ActionResp::success()
}

async fn quit_app(State(state): State<ServerState>) -> (StatusCode, Json<ActionResp>) {
    let _ = state.proxy.send_event(UserEvent::QuitApp);
    ActionResp::success()
}

#[derive(Deserialize)]
struct ActivateInstanceReq {
    #[serde(default)]
    args: Vec<String>,
}

async fn activate_instance(
    State(state): State<ServerState>,
    Json(req): Json<ActivateInstanceReq>,
) -> (StatusCode, Json<ActionResp>) {
    for raw in req.args {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = PathBuf::from(trimmed);
        if path.exists() && path.is_file() {
            state.engine.send(EngineCommand::AddTorrentFile {
                path,
                output_folder: None,
                start_paused: false,
            });
        } else if let Ok(url) = validate_magnet_or_url(trimmed) {
            state.engine.send(EngineCommand::AddMagnetOrUrl {
                url,
                output_folder: None,
                start_paused: false,
            });
        }
    }
    let _ = state.proxy.send_event(UserEvent::ShowWindow);
    ActionResp::success()
}

#[derive(Deserialize)]
struct DeleteReq {
    #[serde(default)]
    delete_files: bool,
}

async fn delete_torrent(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<usize>,
    Json(req): Json<DeleteReq>,
) -> (StatusCode, Json<ActionResp>) {
    state.engine.send(EngineCommand::Delete {
        id,
        delete_files: req.delete_files,
    });
    ActionResp::success()
}

#[derive(Deserialize)]
struct UpdateFilesReq {
    included_indices: Vec<usize>,
}

async fn update_torrent_files(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<usize>,
    Json(req): Json<UpdateFilesReq>,
) -> (StatusCode, Json<ActionResp>) {
    let set: HashSet<usize> = req.included_indices.into_iter().collect();
    state.engine.send(EngineCommand::SetIncludedFiles {
        id,
        included_indices: set,
    });
    ActionResp::success()
}

#[derive(Deserialize)]
struct PathReq {
    path: String,
}

async fn open_file(Json(req): Json<PathReq>) -> (StatusCode, Json<ActionResp>) {
    let path = PathBuf::from(&req.path);
    match open_file_default(&path) {
        Ok(()) => ActionResp::success(),
        Err(msg) => ActionResp::err(StatusCode::BAD_REQUEST, msg),
    }
}

async fn reveal_file(Json(req): Json<PathReq>) -> (StatusCode, Json<ActionResp>) {
    let path = PathBuf::from(&req.path);
    match reveal_in_explorer(&path) {
        Ok(()) => ActionResp::success(),
        Err(msg) => ActionResp::err(StatusCode::BAD_REQUEST, msg),
    }
}

async fn open_folder(Json(req): Json<PathReq>) -> (StatusCode, Json<ActionResp>) {
    let path = PathBuf::from(&req.path);
    match open_dir_in_explorer(&path) {
        Ok(()) => ActionResp::success(),
        Err(msg) => ActionResp::err(StatusCode::BAD_REQUEST, msg),
    }
}

#[derive(Deserialize)]
struct UrlReq {
    url: String,
}

async fn open_url(Json(req): Json<UrlReq>) -> (StatusCode, Json<ActionResp>) {
    let trimmed = req.url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return ActionResp::err(StatusCode::BAD_REQUEST, "Недопустимая ссылка");
    }
    #[cfg(target_os = "windows")]
    {
        if let Err(err) = std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            return ActionResp::err(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Не удалось открыть ссылку: {err}"),
            );
        }
    }
    ActionResp::success()
}

#[derive(Deserialize)]
struct CopyReq {
    text: String,
}

async fn copy_text(Json(req): Json<CopyReq>) -> (StatusCode, Json<ActionResp>) {
    let text = req.text;
    let res = tokio::task::spawn_blocking(move || {
        let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        cb.set_text(text).map_err(|e| e.to_string())
    })
    .await;

    match res {
        Ok(Ok(())) => ActionResp::success(),
        Ok(Err(e)) => ActionResp::err(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => ActionResp::err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
struct PickFolderReq {
    initial: Option<String>,
}

#[derive(Serialize)]
struct PickFolderResp {
    path: Option<String>,
}

async fn pick_folder(Json(req): Json<PickFolderReq>) -> Json<PickFolderResp> {
    let initial = req.initial.map(PathBuf::from);
    let picked = tokio::task::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new().set_title("Выберите папку сохранения");
        if let Some(dir) = initial
            && dir.exists()
        {
            dialog = dialog.set_directory(&dir);
        }
        dialog.pick_folder()
    })
    .await
    .ok()
    .flatten();

    Json(PickFolderResp {
        path: picked.map(|p| p.to_string_lossy().into_owned()),
    })
}

#[derive(Deserialize)]
struct ConfigPatchReq {
    download_dir: Option<PathBuf>,
    language: Option<String>,
    theme: Option<String>,
    dark_mode: Option<bool>,
    glass_effect: Option<bool>,
    glass_opacity: Option<f32>,
    close_to_tray: Option<bool>,
    speed_profile: Option<String>,
    custom_download_kbps: Option<u32>,
    custom_upload_kbps: Option<u32>,
    gaming_download_kbps: Option<u32>,
    gaming_upload_kbps: Option<u32>,
    chart_style: Option<String>,
    progress_palette: Option<String>,
    custom_dl_start: Option<String>,
    custom_dl_mid: Option<String>,
    custom_dl_end: Option<String>,
    custom_seed_start: Option<String>,
    custom_seed_end: Option<String>,
    enable_dht: Option<bool>,
    enable_upnp: Option<bool>,
    enable_utp: Option<bool>,
    enable_lsd: Option<bool>,
    enable_extra_trackers: Option<bool>,
    max_peers_per_torrent: Option<usize>,
    listen_port: Option<Option<u16>>,
    confirm_delete: Option<bool>,
    watch_stream_mode: Option<String>,
    torrserver_url: Option<String>,
    lampac_url: Option<String>,
    jacred_url: Option<String>,
    tmdb_api_key: Option<String>,
    external_player: Option<String>,
    watch_auto_cleanup_temp: Option<bool>,
}

#[derive(Serialize)]
struct ConfigUpdateResp {
    ok: bool,
    config: AppConfig,
    message: Option<String>,
}

async fn update_config(
    State(state): State<ServerState>,
    Json(patch): Json<ConfigPatchReq>,
) -> (StatusCode, Json<ConfigUpdateResp>) {
    let speed_changed = patch.speed_profile.is_some()
        || patch.custom_download_kbps.is_some()
        || patch.custom_upload_kbps.is_some()
        || patch.gaming_download_kbps.is_some()
        || patch.gaming_upload_kbps.is_some();

    let updated = {
        let mut current = state.config.write().unwrap_or_else(|e| e.into_inner());
        let mut guard = current.clone();
        if let Some(dir) = patch.download_dir
            && !dir.as_os_str().is_empty()
        {
            guard.download_dir = dir;
        }
        if let Some(lang) = patch.language
            && matches!(lang.as_str(), "en" | "ru" | "fr")
        {
            guard.language = lang;
        }
        if let Some(theme) = patch.theme {
            guard.theme = theme;
            guard.dark_mode = guard.is_dark_theme();
        } else if let Some(v) = patch.dark_mode {
            guard.dark_mode = v;
            guard.theme = if v {
                "aether_dark".to_string()
            } else {
                "flat_light".to_string()
            };
        }
        if let Some(v) = patch.glass_effect {
            guard.glass_effect = v;
        }
        if let Some(v) = patch.glass_opacity {
            guard.glass_opacity = v.clamp(0.45, 0.98);
        }
        if let Some(v) = patch.close_to_tray {
            guard.close_to_tray = v;
        }
        if let Some(v) = patch.speed_profile {
            guard.speed_profile = v;
        }
        if let Some(v) = patch.custom_download_kbps {
            guard.custom_download_kbps = v;
        }
        if let Some(v) = patch.custom_upload_kbps {
            guard.custom_upload_kbps = v;
        }
        if let Some(v) = patch.gaming_download_kbps {
            guard.gaming_download_kbps = v;
        }
        if let Some(v) = patch.gaming_upload_kbps {
            guard.gaming_upload_kbps = v;
        }
        if let Some(v) = patch.chart_style {
            guard.chart_style = v;
        }
        if let Some(v) = patch.progress_palette {
            guard.progress_palette = v;
        }
        if let Some(v) = patch.custom_dl_start {
            guard.custom_dl_start = v;
        }
        if let Some(v) = patch.custom_dl_mid {
            guard.custom_dl_mid = v;
        }
        if let Some(v) = patch.custom_dl_end {
            guard.custom_dl_end = v;
        }
        if let Some(v) = patch.custom_seed_start {
            guard.custom_seed_start = v;
        }
        if let Some(v) = patch.custom_seed_end {
            guard.custom_seed_end = v;
        }
        if let Some(v) = patch.enable_dht {
            guard.enable_dht = v;
        }
        if let Some(v) = patch.enable_upnp {
            guard.enable_upnp = v;
        }
        if let Some(v) = patch.enable_utp {
            guard.enable_utp = v;
        }
        if let Some(v) = patch.enable_lsd {
            guard.enable_lsd = v;
        }
        if let Some(v) = patch.enable_extra_trackers {
            guard.enable_extra_trackers = v;
        }
        if let Some(v) = patch.max_peers_per_torrent {
            guard.max_peers_per_torrent = v.clamp(16, 512);
        }
        if let Some(v) = patch.listen_port {
            guard.listen_port = v.filter(|&p| p > 0);
        }
        if let Some(v) = patch.confirm_delete {
            guard.confirm_delete = v;
        }
        if let Some(v) = patch.watch_stream_mode
            && matches!(v.as_str(), "builtin" | "torrserver")
        {
            guard.watch_stream_mode = v;
        }
        if let Some(v) = patch.torrserver_url {
            guard.torrserver_url = v;
        }
        if let Some(v) = patch.lampac_url {
            guard.lampac_url = v;
        }
        if let Some(v) = patch.jacred_url {
            guard.jacred_url = v;
        }
        if let Some(v) = patch.tmdb_api_key {
            guard.tmdb_api_key = v;
        }
        if let Some(v) = patch.external_player {
            guard.external_player = v;
        }
        if let Some(v) = patch.watch_auto_cleanup_temp {
            guard.watch_auto_cleanup_temp = v;
        }
        if let Err(err) = guard.save() {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ConfigUpdateResp {
                    ok: false,
                    config: current.clone(),
                    message: Some(err.user_message()),
                }),
            );
        }
        *current = guard.clone();
        guard
    };

    if speed_changed {
        let (download_bps, upload_bps) = updated.effective_limits_bps();
        state.engine.send(EngineCommand::SetSpeedLimits {
            download_bps,
            upload_bps,
        });
    }

    let _ = state.proxy.send_event(UserEvent::ApplyThemeAndGlass);
    (
        StatusCode::OK,
        Json(ConfigUpdateResp {
            ok: true,
            config: updated,
            message: None,
        }),
    )
}

async fn check_updates() -> Json<UpdateCheckResult> {
    Json(updater::check_for_updates().await)
}

async fn update_install_status() -> Json<updater::InstallStatus> {
    Json(updater::install_status())
}

fn open_dir_in_explorer(path: &Path) -> Result<(), String> {
    if !path.exists() {
        std::fs::create_dir_all(path)
            .map_err(|e| format!("Не удалось открыть или создать папку: {e}"))?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Не удалось запустить Проводник: {e}"))?;
    }
    Ok(())
}

fn open_file_default(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("Файл или папка ещё не созданы на диске".to_string());
    }
    if path.is_dir() {
        return open_dir_in_explorer(path);
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Не удалось открыть файл: {e}"))?;
    }
    Ok(())
}

fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    if !path.exists() {
        if let Some(parent) = path.parent()
            && parent.exists()
        {
            return open_dir_in_explorer(parent);
        }
        return Err("Путь пока не существует на диске".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let sanitized = path.display().to_string().replace('"', "");
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{sanitized}\""))
            .spawn()
            .map_err(|e| format!("Не удалось открыть Проводник: {e}"))?;
    }
    Ok(())
}
