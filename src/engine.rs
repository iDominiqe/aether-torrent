use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, DhtSessionConfig,
    ListenerMode, ListenerOptions, PeerConnectionOptions, Session, SessionOptions,
    SessionPersistenceConfig, TorrentStatsState, api::TorrentIdOrHash,
    http_api_types::PeerStatsFilter, limits::LimitsConfig,
};
use tokio::sync::{mpsc, watch};
use tracing::{error, info, warn};

use crate::{
    bandwidth::BandwidthTracker,
    config::{AppConfig, session_persistence_dir},
    error::AppError,
    geoip::GeoIpResolver,
    models::{
        EngineSnapshot, PeerItemView, SpeedPoint, ToastNotification, TorrentFileView,
        TorrentItemView, TorrentStatusKind, aggregate_countries, compute_eta_seconds, format_eta,
    },
};

const HISTORY_LEN: usize = 180;

const DEFAULT_BOOTSTRAP_TRACKERS: [&str; 5] = [
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "https://tracker.tamersunion.org:443/announce",
];

pub trait StreamReader: tokio::io::AsyncRead + tokio::io::AsyncSeek + Unpin + Send {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncSeek + Unpin + Send> StreamReader for T {}
pub type BoxedStreamReader = Box<dyn StreamReader>;

/// Commands sent from the UI/HTTP server to the background BitTorrent session actor.
pub enum EngineCommand {
    AddMagnetOrUrl {
        url: String,
        output_folder: Option<PathBuf>,
        start_paused: bool,
    },
    AddTorrentFile {
        path: PathBuf,
        output_folder: Option<PathBuf>,
        start_paused: bool,
    },
    Pause(usize),
    Resume(usize),
    Delete {
        id: usize,
        delete_files: bool,
    },
    SetIncludedFiles {
        id: usize,
        included_indices: HashSet<usize>,
    },
    SetSpeedLimits {
        download_bps: Option<NonZeroU32>,
        upload_bps: Option<NonZeroU32>,
    },
    PauseAll,
    ResumeAll,
    ResetBandwidthStats,
    OpenFileStream {
        id: usize,
        file_id: usize,
        reply: tokio::sync::oneshot::Sender<Result<(BoxedStreamReader, u64, String), String>>,
    },
    AddMagnetForStream {
        url: String,
        output_folder: Option<PathBuf>,
        reply: tokio::sync::oneshot::Sender<Result<(usize, bool), String>>,
    },
    Shutdown,
}

/// Handle shared between the embedded Axum server and the native window loop.
#[derive(Clone)]
pub struct EngineHandle {
    cmd_tx: mpsc::UnboundedSender<EngineCommand>,
    snapshot_rx: watch::Receiver<EngineSnapshot>,
    toasts: Arc<Mutex<VecDeque<ToastNotification>>>,
}

impl EngineHandle {
    /// Spawns the `librqbit` session loop onto the provided Tokio runtime.
    pub fn start(runtime: &tokio::runtime::Runtime, config: AppConfig) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (snapshot_tx, snapshot_rx) = watch::channel(EngineSnapshot {
            dht_enabled: config.enable_dht,
            utp_enabled: config.enable_utp,
            lsd_enabled: config.enable_lsd,
            speed_history: vec![SpeedPoint::default(); HISTORY_LEN],
            ..Default::default()
        });
        let toasts = Arc::new(Mutex::new(VecDeque::new()));
        let toasts_worker = Arc::clone(&toasts);

        runtime.spawn(async move {
            run_session_loop(config, cmd_rx, snapshot_tx, toasts_worker).await;
        });

        Self {
            cmd_tx,
            snapshot_rx,
            toasts,
        }
    }

    pub fn send(&self, cmd: EngineCommand) {
        if let Err(err) = self.cmd_tx.send(cmd) {
            warn!(error = %err, "Failed to send command to BitTorrent engine");
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        self.snapshot_rx.borrow().clone()
    }

    pub fn push_toast(&self, message: impl Into<String>, is_error: bool) {
        let mut guard = self.toasts.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(ToastNotification {
            message: message.into(),
            is_error,
        });
        while guard.len() > 8 {
            guard.pop_front();
        }
    }

    pub fn drain_toasts(&self) -> Vec<ToastNotification> {
        let mut guard = self.toasts.lock().unwrap_or_else(|e| e.into_inner());
        guard.drain(..).collect()
    }

    pub async fn shutdown(&self) {
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        self.cmd_tx.closed().await;
    }

    pub async fn open_file_stream(
        &self,
        id: usize,
        file_id: usize,
    ) -> Result<(BoxedStreamReader, u64, String), String> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        if self
            .cmd_tx
            .send(EngineCommand::OpenFileStream {
                id,
                file_id,
                reply: tx,
            })
            .is_err()
        {
            return Err("Движок торрентов остановлен".to_string());
        }
        rx.await
            .map_err(|_| "Не удалось получить поток от движка".to_string())?
    }

    pub async fn add_magnet_for_stream(
        &self,
        url: String,
        output_folder: Option<PathBuf>,
    ) -> Result<(usize, bool), String> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        if self
            .cmd_tx
            .send(EngineCommand::AddMagnetForStream {
                url,
                output_folder,
                reply: tx,
            })
            .is_err()
        {
            return Err("Движок торрентов остановлен".to_string());
        }
        rx.await
            .map_err(|_| "Не удалось добавить торрент для стриминга".to_string())?
    }
}

struct TelemetryState {
    started_at: Instant,
    last_bw_flush: Instant,
    bandwidth: BandwidthTracker,
    prev_peers: HashMap<(usize, String), (u64, u64, Instant)>,
    peer_ema_speeds: HashMap<(usize, String), (f64, f64)>,
    prev_torrent_bytes: HashMap<usize, (u64, u64, Instant)>,
    torrent_ema_speeds: HashMap<usize, (f64, f64)>,
    global_history: VecDeque<SpeedPoint>,
    torrent_histories: HashMap<usize, VecDeque<SpeedPoint>>,
}

impl TelemetryState {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started_at: now,
            last_bw_flush: now,
            bandwidth: BandwidthTracker::load(),
            prev_peers: HashMap::new(),
            peer_ema_speeds: HashMap::new(),
            prev_torrent_bytes: HashMap::new(),
            torrent_ema_speeds: HashMap::new(),
            global_history: VecDeque::from(vec![SpeedPoint::default(); HISTORY_LEN]),
            torrent_histories: HashMap::new(),
        }
    }
}

async fn run_session_loop(
    config: AppConfig,
    mut cmd_rx: mpsc::UnboundedReceiver<EngineCommand>,
    snapshot_tx: watch::Sender<EngineSnapshot>,
    toasts: Arc<Mutex<VecDeque<ToastNotification>>>,
) {
    if let Err(err) = tokio::fs::create_dir_all(&config.download_dir).await {
        warn!(path = ?config.download_dir, error = %err, "Could not ensure default download dir");
    }
    let persistence_dir = session_persistence_dir();
    if let Err(err) = tokio::fs::create_dir_all(&persistence_dir).await {
        warn!(path = ?persistence_dir, error = %err, "Could not ensure session persistence dir");
    }

    let geoip = GeoIpResolver::start();

    let session = match init_session(&config, &persistence_dir, &toasts).await {
        Ok(s) => s,
        Err(err) => {
            let msg = err.user_message();
            error!(error = %msg, "BitTorrent session initialization failed");
            let _ = snapshot_tx.send(EngineSnapshot {
                ready: false,
                init_error: Some(msg.clone()),
                dht_enabled: config.enable_dht,
                utp_enabled: config.enable_utp,
                lsd_enabled: config.enable_lsd,
                speed_history: vec![SpeedPoint::default(); HISTORY_LEN],
                ..Default::default()
            });
            queue_toast(&toasts, msg, true);
            return;
        }
    };

    info!("librqbit session initialized successfully");
    let mut telemetry = TelemetryState::new();
    let initial = build_snapshot(&session, &config, &geoip, &mut telemetry, false);
    let mut is_active = snapshot_is_active(&initial);
    let _ = snapshot_tx.send(initial);

    let mut next_tick = tokio::time::Instant::now() + telemetry_interval(is_active);

    loop {
        tokio::select! {
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                if matches!(cmd, EngineCommand::Shutdown) {
                    info!("Shutting down librqbit session");
                    telemetry.bandwidth.flush();
                    session.stop().await;
                    break;
                }
                if matches!(cmd, EngineCommand::ResetBandwidthStats) {
                    telemetry.bandwidth.reset();
                    let snap = build_snapshot(&session, &config, &geoip, &mut telemetry, false);
                    is_active = snapshot_is_active(&snap);
                    let _ = snapshot_tx.send(snap);
                    next_tick = tokio::time::Instant::now() + telemetry_interval(is_active);
                    continue;
                }
                handle_command(&session, cmd, &toasts).await;
                let snap = build_snapshot(&session, &config, &geoip, &mut telemetry, false);
                is_active = snapshot_is_active(&snap);
                let _ = snapshot_tx.send(snap);
                next_tick = tokio::time::Instant::now() + telemetry_interval(is_active);
            }
            _ = tokio::time::sleep_until(next_tick) => {
                let snap = build_snapshot(&session, &config, &geoip, &mut telemetry, true);
                is_active = snapshot_is_active(&snap);
                let _ = snapshot_tx.send(snap);
                next_tick = tokio::time::Instant::now() + telemetry_interval(is_active);
            }
        }
    }
}

fn snapshot_is_active(snap: &EngineSnapshot) -> bool {
    snap.total_download_bps > 0
        || snap.total_upload_bps > 0
        || snap.torrents.iter().any(|t| {
            matches!(
                t.status,
                TorrentStatusKind::Downloading | TorrentStatusKind::Initializing
            )
        })
}

fn telemetry_interval(active: bool) -> Duration {
    if active {
        Duration::from_millis(200)
    } else {
        Duration::from_millis(1000)
    }
}

async fn init_session(
    config: &AppConfig,
    persistence_dir: &std::path::Path,
    toasts: &Arc<Mutex<VecDeque<ToastNotification>>>,
) -> Result<Arc<Session>, AppError> {
    let mut trackers = HashSet::new();
    if config.enable_extra_trackers {
        for raw in DEFAULT_BOOTSTRAP_TRACKERS {
            if let Ok(parsed) = url::Url::parse(raw) {
                trackers.insert(parsed);
            }
        }
    }

    let (init_dl_limit, init_ul_limit) = config.effective_limits_bps();
    let build_opts = |port: u16| SessionOptions {
        dht: if config.enable_dht {
            Some(DhtSessionConfig::default())
        } else {
            None
        },
        fastresume: true,
        persistence: Some(SessionPersistenceConfig::Json {
            folder: Some(persistence_dir.to_path_buf()),
        }),
        listen: Some(ListenerOptions {
            mode: if config.enable_utp {
                ListenerMode::TcpAndUtp
            } else {
                ListenerMode::TcpOnly
            },
            listen_addr: SocketAddr::from(([0, 0, 0, 0], port)),
            enable_upnp_port_forwarding: config.enable_upnp,
            ..Default::default()
        }),
        connect: Some(ConnectionOptions {
            enable_tcp: true,
            proxy_url: None,
            peer_opts: Some(PeerConnectionOptions {
                connect_timeout: Some(Duration::from_secs(8)),
                read_write_timeout: Some(Duration::from_secs(15)),
                keep_alive_interval: Some(Duration::from_secs(45)),
                max_request_window: Some(256),
            }),
        }),
        ratelimits: LimitsConfig {
            download_bps: init_dl_limit,
            upload_bps: init_ul_limit,
        },
        concurrent_init_limit: Some(6),
        peer_limit: Some(config.max_peers_per_torrent.clamp(16, 512)),
        disable_local_service_discovery: !config.enable_lsd,
        trackers: trackers.clone(),
        ..Default::default()
    };

    let desired_port = config.listen_port.unwrap_or(0);
    match Session::new_with_opts(config.download_dir.clone(), build_opts(desired_port)).await {
        Ok(session) => Ok(session),
        Err(first_err) if desired_port != 0 => {
            warn!(
                port = desired_port,
                error = %first_err,
                "Configured listen port busy or unavailable, retrying with ephemeral port"
            );
            queue_toast(
                toasts,
                format!("Порт {desired_port} занят — выбран автоматический сетевой порт"),
                false,
            );
            Session::new_with_opts(config.download_dir.clone(), build_opts(0))
                .await
                .map_err(|e| AppError::SessionInit(format!("{e:#}")))
        }
        Err(err) => Err(AppError::SessionInit(format!("{err:#}"))),
    }
}

async fn handle_command(
    session: &Arc<Session>,
    cmd: EngineCommand,
    toasts: &Arc<Mutex<VecDeque<ToastNotification>>>,
) {
    match cmd {
        EngineCommand::AddMagnetOrUrl {
            url,
            output_folder,
            start_paused,
        } => {
            let opts = AddTorrentOptions {
                paused: start_paused,
                overwrite: true,
                output_folder: output_folder.map(|p| p.to_string_lossy().into_owned()),
                ..Default::default()
            };
            match session.add_torrent(AddTorrent::from_url(url), Some(opts)).await {
                Ok(resp) => emit_add_response_toast(resp, toasts),
                Err(err) => emit_error(AppError::TorrentAdd(format!("{err:#}")), toasts),
            }
        }
        EngineCommand::AddTorrentFile {
            path,
            output_folder,
            start_paused,
        } => match tokio::fs::read(&path).await {
            Ok(bytes) => {
                let opts = AddTorrentOptions {
                    paused: start_paused,
                    overwrite: true,
                    output_folder: output_folder.map(|p| p.to_string_lossy().into_owned()),
                    ..Default::default()
                };
                match session
                    .add_torrent(AddTorrent::from_bytes(bytes), Some(opts))
                    .await
                {
                    Ok(resp) => emit_add_response_toast(resp, toasts),
                    Err(err) => emit_error(AppError::TorrentAdd(format!("{err:#}")), toasts),
                }
            }
            Err(source) => emit_error(
                AppError::TorrentRead {
                    path: path.display().to_string(),
                    source,
                },
                toasts,
            ),
        },
        EngineCommand::Pause(id) => {
            let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
                emit_error(
                    AppError::TorrentAction("торрент не найден в сессии".to_string()),
                    toasts,
                );
                return;
            };
            if let Err(err) = session.pause(&handle).await {
                emit_error(
                    AppError::TorrentAction(format!("не удалось поставить на паузу: {err:#}")),
                    toasts,
                );
            }
        }
        EngineCommand::Resume(id) => {
            let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
                emit_error(
                    AppError::TorrentAction("торрент не найден в сессии".to_string()),
                    toasts,
                );
                return;
            };
            if let Err(err) = session.unpause(&handle).await {
                emit_error(
                    AppError::TorrentAction(format!("не удалось возобновить загрузку: {err:#}")),
                    toasts,
                );
            }
        }
        EngineCommand::Delete { id, delete_files } => {
            match session.delete(TorrentIdOrHash::Id(id), delete_files).await {
                Ok(()) => {
                    let msg = if delete_files {
                        "Торрент и скачанные файлы удалены"
                    } else {
                        "Торрент удалён из списка (файлы сохранены на диске)"
                    };
                    queue_toast(toasts, msg.to_string(), false);
                }
                Err(err) => emit_error(
                    AppError::TorrentAction(format!("не удалось удалить торрент: {err:#}")),
                    toasts,
                ),
            }
        }
        EngineCommand::SetIncludedFiles {
            id,
            included_indices,
        } => {
            let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
                emit_error(
                    AppError::TorrentAction("торрент не найден в сессии".to_string()),
                    toasts,
                );
                return;
            };
            if let Err(err) = session.update_only_files(&handle, &included_indices).await {
                emit_error(
                    AppError::TorrentAction(format!(
                        "не удалось обновить выбор файлов: {err:#}"
                    )),
                    toasts,
                );
            }
        }
        EngineCommand::SetSpeedLimits {
            download_bps,
            upload_bps,
        } => {
            session.ratelimits.set_download_bps(download_bps);
            session.ratelimits.set_upload_bps(upload_bps);
        }
        EngineCommand::PauseAll => {
            let handles: Vec<_> = session.with_torrents(|iter| iter.map(|(_, h)| h.clone()).collect());
            for h in handles {
                let _ = session.pause(&h).await;
            }
            queue_toast(toasts, "Все загрузки приостановлены".to_string(), false);
        }
        EngineCommand::ResumeAll => {
            let handles: Vec<_> = session.with_torrents(|iter| iter.map(|(_, h)| h.clone()).collect());
            for h in handles {
                let _ = session.unpause(&h).await;
            }
            queue_toast(toasts, "Все загрузки возобновлены".to_string(), false);
        }
        EngineCommand::OpenFileStream { id, file_id, reply } => {
            let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
                let _ = reply.send(Err("Торрент не найден в сессии".to_string()));
                return;
            };
            if handle.is_paused() {
                let _ = session.unpause(&handle).await;
            }
            let filename = handle
                .metadata
                .load_full()
                .and_then(|meta| {
                    meta.file_infos
                        .get(file_id)
                        .map(|f| f.relative_filename.to_string_lossy().into_owned())
                })
                .unwrap_or_else(|| format!("stream_{id}_{file_id}.mp4"));

            let res = handle
                .stream(file_id)
                .await
                .map(|s| {
                    let len = s.len() as u64;
                    let boxed: BoxedStreamReader = Box::new(s);
                    (boxed, len, filename)
                })
                .map_err(|e| format!("{e:#}"));
            let _ = reply.send(res);
        }
        EngineCommand::AddMagnetForStream {
            url,
            output_folder,
            reply,
        } => {
            let opts = AddTorrentOptions {
                paused: false,
                overwrite: true,
                output_folder: output_folder.map(|p| p.to_string_lossy().into_owned()),
                ..Default::default()
            };
            let res = match session.add_torrent(AddTorrent::from_url(url), Some(opts)).await {
                Ok(AddTorrentResponse::Added(id, _)) => Ok((id, false)),
                Ok(AddTorrentResponse::AlreadyManaged(id, handle)) => {
                    if handle.is_paused() {
                        let _ = session.unpause(&handle).await;
                    }
                    Ok((id, true))
                }
                Ok(AddTorrentResponse::ListOnly(_)) => {
                    Err("Торрент добавлен только в режиме списка".to_string())
                }
                Err(err) => Err(format!("{err:#}")),
            };
            let _ = reply.send(res);
        }
        EngineCommand::ResetBandwidthStats | EngineCommand::Shutdown => {}
    }
}

fn queue_toast(
    toasts: &Arc<Mutex<VecDeque<ToastNotification>>>,
    message: String,
    is_error: bool,
) {
    let mut guard = toasts.lock().unwrap_or_else(|e| e.into_inner());
    guard.push_back(ToastNotification { message, is_error });
    while guard.len() > 8 {
        guard.pop_front();
    }
}

fn emit_add_response_toast(
    resp: AddTorrentResponse,
    toasts: &Arc<Mutex<VecDeque<ToastNotification>>>,
) {
    match resp {
        AddTorrentResponse::Added(id, handle) => {
            let name = handle.name().unwrap_or_else(|| format!("Торрент #{id}"));
            queue_toast(toasts, format!("Добавлен: {name}"), false);
        }
        AddTorrentResponse::AlreadyManaged(id, handle) => {
            let name = handle.name().unwrap_or_else(|| format!("Торрент #{id}"));
            queue_toast(toasts, format!("Торрент уже в списке: {name}"), false);
        }
        AddTorrentResponse::ListOnly(_) => {}
    }
}

fn emit_error(err: AppError, toasts: &Arc<Mutex<VecDeque<ToastNotification>>>) {
    let msg = err.user_message();
    warn!(error = %msg, "Engine action error");
    queue_toast(toasts, msg, true);
}

fn build_snapshot(
    session: &Session,
    config: &AppConfig,
    geoip: &GeoIpResolver,
    telemetry: &mut TelemetryState,
    record_history: bool,
) -> EngineSnapshot {
    let now = Instant::now();
    let mut active_torrent_ids = HashSet::new();
    let mut active_peer_keys = HashSet::new();

    struct RawPeerEntry {
        addr: String,
        fetched_bytes: u64,
        uploaded_bytes: u64,
        protocol: &'static str,
        client_name: String,
    }

    let mut raw_torrents = session.with_torrents(|iter| {
        iter.map(|(id, handle)| {
            let stats = handle.stats();
            let meta_guard = handle.metadata.load();
            let meta = meta_guard.as_ref();

            let status = match stats.state {
                TorrentStatsState::Initializing { paused: true } | TorrentStatsState::Paused => {
                    TorrentStatusKind::Paused
                }
                TorrentStatsState::Initializing { paused: false } => {
                    TorrentStatusKind::Initializing
                }
                TorrentStatsState::Live => {
                    if stats.finished {
                        TorrentStatusKind::Seeding
                    } else {
                        TorrentStatusKind::Downloading
                    }
                }
                TorrentStatsState::Error => TorrentStatusKind::Error,
            };

            let (download_speed_bps, upload_speed_bps, peers_live, peers_seen, peers_seeders) =
                if let Some(live) = stats.live.as_ref() {
                    (
                        live.download_speed.as_bytes(),
                        live.upload_speed.as_bytes(),
                        live.snapshot.peer_stats.live,
                        live.snapshot.peer_stats.seen,
                        live.snapshot.peer_stats.live_seeders,
                    )
                } else {
                    (0, 0, 0, 0, 0)
                };

            let raw_peers: Vec<RawPeerEntry> = if let Some(live) = handle.live() {
                let peer_snap = live.per_peer_stats_snapshot(PeerStatsFilter::default());
                peer_snap
                    .peers
                    .into_iter()
                    .map(|(addr, pstats)| {
                        let protocol = match pstats.conn_kind.as_ref().map(|k| format!("{k:?}")) {
                            Some(s) if s.contains("Tcp") => "TCP",
                            Some(s) if s.contains("Utp") => "uTP",
                            Some(s) if s.contains("Socks") => "SOCKS",
                            _ => "",
                        };
                        RawPeerEntry {
                            addr,
                            fetched_bytes: pstats.counters.fetched_bytes,
                            uploaded_bytes: pstats.counters.uploaded_bytes,
                            protocol,
                            client_name: pstats.client_name.unwrap_or_default(),
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let progress_fraction = if stats.total_bytes == 0 {
                if stats.finished { 1.0 } else { 0.0 }
            } else {
                (stats.progress_bytes as f64 / stats.total_bytes as f64).clamp(0.0, 1.0) as f32
            };

            let eta_seconds = compute_eta_seconds(
                stats.total_bytes.saturating_sub(stats.progress_bytes),
                download_speed_bps,
            );
            let eta_label = format_eta(eta_seconds, status, stats.finished);

            let only_files = handle.only_files();
            let files = if let Some(m) = meta {
                m.info
                    .iter_file_details()
                    .enumerate()
                    .filter(|(_, d)| !d.attrs().padding)
                    .map(|(idx, d)| {
                        let downloaded_bytes = stats.file_progress.get(idx).copied().unwrap_or(0);
                        let included = only_files
                            .as_ref()
                            .map(|selected| selected.contains(&idx))
                            .unwrap_or(true);
                        TorrentFileView {
                            index: idx,
                            name: d.filename.to_string(),
                            length: d.len,
                            downloaded_bytes,
                            included,
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            };

            let total_pieces = meta.map(|m| m.info.lengths().total_pieces()).unwrap_or(0);
            let name = handle
                .name()
                .or_else(|| meta.and_then(|m| m.info.name().map(|n| n.into_owned())))
                .unwrap_or_else(|| format!("Торрент #{id}"));

            (
                TorrentItemView {
                    id,
                    info_hash: handle.shared().info_hash.as_string(),
                    name,
                    output_folder: handle.output_folder().to_string_lossy().into_owned(),
                    status,
                    status_label: status.label(),
                    error_message: stats.error,
                    progress_bytes: stats.progress_bytes,
                    total_bytes: stats.total_bytes,
                    uploaded_bytes: stats.uploaded_bytes,
                    progress_fraction,
                    download_speed_bps,
                    upload_speed_bps,
                    eta_seconds,
                    eta_label,
                    peers_live,
                    peers_seen,
                    peers_seeders,
                    total_pieces,
                    finished: stats.finished,
                    files,
                    peers: Vec::new(),
                    countries: Vec::new(),
                    speed_history: Vec::new(),
                },
                raw_peers,
            )
        })
        .collect::<Vec<_>>()
    });

    raw_torrents.sort_by_key(|(t, _)| t.id);

    let mut all_peers = Vec::new();
    let mut torrents = Vec::with_capacity(raw_torrents.len());
    let mut tick_down_delta = 0u64;
    let mut tick_up_delta = 0u64;

    for (mut item, raw_peers) in raw_torrents {
        active_torrent_ids.insert(item.id);

        let rqbit_down_bps = item.download_speed_bps;
        let rqbit_up_bps = item.upload_speed_bps;

        let mut peer_sum_inst_down = 0.0f64;
        let mut peer_sum_inst_up = 0.0f64;
        let mut peers = Vec::with_capacity(raw_peers.len());
        for raw in &raw_peers {
            let key = (item.id, raw.addr.clone());
            active_peer_keys.insert(key.clone());

            let (inst_down, inst_up) =
                if let Some((prev_down, prev_up, prev_time)) = telemetry.prev_peers.get(&key) {
                    let dd = raw.fetched_bytes.saturating_sub(*prev_down);
                    let ud = raw.uploaded_bytes.saturating_sub(*prev_up);
                    tick_down_delta = tick_down_delta.saturating_add(dd);
                    tick_up_delta = tick_up_delta.saturating_add(ud);
                    let dt = now.duration_since(*prev_time).as_secs_f64();
                    if dt > 0.02 {
                        (dd as f64 / dt, ud as f64 / dt)
                    } else {
                        (0.0, 0.0)
                    }
                } else {
                    (0.0, 0.0)
                };

            peer_sum_inst_down += inst_down;
            peer_sum_inst_up += inst_up;

            telemetry
                .prev_peers
                .insert(key.clone(), (raw.fetched_bytes, raw.uploaded_bytes, now));

            let (ema_down, ema_up) = telemetry
                .peer_ema_speeds
                .entry(key)
                .and_modify(|(d, u)| {
                    *d = if inst_down == 0.0 && *d < 32.0 {
                        0.0
                    } else {
                        *d * 0.65 + inst_down * 0.35
                    };
                    *u = if inst_up == 0.0 && *u < 32.0 {
                        0.0
                    } else {
                        *u * 0.65 + inst_up * 0.35
                    };
                })
                .or_insert((inst_down, inst_up));

            let (ip_str, geo) = match parse_ip_from_addr(&raw.addr) {
                Some(ip) => (ip.to_string(), geoip.lookup_or_queue(ip)),
                None => (raw.addr.clone(), crate::models::GeoLocation::unknown()),
            };

            peers.push(PeerItemView {
                addr: raw.addr.clone(),
                ip: ip_str,
                country_code: geo.country_code,
                country_name: geo.country_name,
                city: geo.city,
                isp: geo.isp,
                client_name: raw.client_name.clone(),
                protocol: raw.protocol,
                fetched_bytes: raw.fetched_bytes,
                uploaded_bytes: raw.uploaded_bytes,
                download_speed_bps: ema_down.max(0.0).round() as u64,
                upload_speed_bps: ema_up.max(0.0).round() as u64,
            });
        }

        let (torr_inst_down, torr_inst_up) =
            if let Some((prev_prog, prev_up, prev_time)) = telemetry.prev_torrent_bytes.get(&item.id)
            {
                let dt = now.duration_since(*prev_time).as_secs_f64();
                if dt > 0.02 {
                    (
                        item.progress_bytes.saturating_sub(*prev_prog) as f64 / dt,
                        item.uploaded_bytes.saturating_sub(*prev_up) as f64 / dt,
                    )
                } else {
                    (0.0, 0.0)
                }
            } else {
                (rqbit_down_bps as f64, rqbit_up_bps as f64)
            };
        telemetry
            .prev_torrent_bytes
            .insert(item.id, (item.progress_bytes, item.uploaded_bytes, now));

        let (smooth_down, smooth_up) = match item.status {
            TorrentStatusKind::Paused | TorrentStatusKind::Error => {
                telemetry.torrent_ema_speeds.insert(item.id, (0.0, 0.0));
                (0.0, 0.0)
            }
            _ => {
                let block_down = peer_sum_inst_down.max(torr_inst_down);
                let block_up = peer_sum_inst_up.max(torr_inst_up);
                let raw_down = if item.status == TorrentStatusKind::Seeding {
                    0.0
                } else if !raw_peers.is_empty() {
                    block_down * 0.72 + (rqbit_down_bps as f64) * 0.28
                } else {
                    rqbit_down_bps as f64
                };
                let raw_up = if !raw_peers.is_empty() {
                    block_up * 0.72 + (rqbit_up_bps as f64) * 0.28
                } else {
                    rqbit_up_bps as f64
                };

                let entry = telemetry
                    .torrent_ema_speeds
                    .entry(item.id)
                    .and_modify(|(d, u)| {
                        *d = if raw_down == 0.0 && *d < 32.0 {
                            0.0
                        } else {
                            *d * 0.68 + raw_down * 0.32
                        };
                        *u = if raw_up == 0.0 && *u < 32.0 {
                            0.0
                        } else {
                            *u * 0.68 + raw_up * 0.32
                        };
                    })
                    .or_insert((raw_down, raw_up));
                *entry
            }
        };

        item.download_speed_bps = if item.status == TorrentStatusKind::Seeding {
            0
        } else {
            smooth_down.max(0.0).round() as u64
        };
        item.upload_speed_bps = smooth_up.max(0.0).round() as u64;
        item.eta_seconds = compute_eta_seconds(
            item.total_bytes.saturating_sub(item.progress_bytes),
            item.download_speed_bps,
        );
        item.eta_label = format_eta(item.eta_seconds, item.status, item.finished);

        peers.sort_by(|a, b| {
            let a_total = a.download_speed_bps.saturating_add(a.upload_speed_bps);
            let b_total = b.download_speed_bps.saturating_add(b.upload_speed_bps);
            b_total
                .cmp(&a_total)
                .then_with(|| b.fetched_bytes.cmp(&a.fetched_bytes))
        });

        item.countries = aggregate_countries(&peers);
        all_peers.extend(peers.iter().cloned());
        peers.truncate(100);
        item.peers = peers;

        let history = telemetry
            .torrent_histories
            .entry(item.id)
            .or_insert_with(|| VecDeque::from(vec![SpeedPoint::default(); HISTORY_LEN]));
        if record_history {
            if history.len() >= HISTORY_LEN {
                history.pop_front();
            }
            history.push_back(SpeedPoint {
                down_bps: item.download_speed_bps,
                up_bps: item.upload_speed_bps,
            });
        }
        item.speed_history = history.iter().copied().collect();
        torrents.push(item);
    }

    telemetry
        .prev_peers
        .retain(|k, _| active_peer_keys.contains(k));
    telemetry
        .peer_ema_speeds
        .retain(|k, _| active_peer_keys.contains(k));
    telemetry
        .prev_torrent_bytes
        .retain(|id, _| active_torrent_ids.contains(id));
    telemetry
        .torrent_ema_speeds
        .retain(|id, _| active_torrent_ids.contains(id));
    telemetry
        .torrent_histories
        .retain(|id, _| active_torrent_ids.contains(id));

    let total_download_bps = torrents
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.download_speed_bps));
    let total_upload_bps = torrents
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.upload_speed_bps));

    if record_history {
        if telemetry.global_history.len() >= HISTORY_LEN {
            telemetry.global_history.pop_front();
        }
        telemetry.global_history.push_back(SpeedPoint {
            down_bps: total_download_bps,
            up_bps: total_upload_bps,
        });
    }

    all_peers.sort_by(|a, b| {
        let a_total = a.download_speed_bps.saturating_add(a.upload_speed_bps);
        let b_total = b.download_speed_bps.saturating_add(b.upload_speed_bps);
        b_total
            .cmp(&a_total)
            .then_with(|| b.fetched_bytes.cmp(&a.fetched_bytes))
    });
    let all_countries = aggregate_countries(&all_peers);
    all_peers.truncate(120);
    telemetry.bandwidth.record_delta(tick_down_delta, tick_up_delta);
    if now.duration_since(telemetry.last_bw_flush) >= Duration::from_secs(12) {
        telemetry.bandwidth.flush();
        telemetry.last_bw_flush = now;
    }

    EngineSnapshot {
        ready: true,
        init_error: None,
        timestamp_ms: telemetry.started_at.elapsed().as_millis() as u64,
        torrents,
        total_download_bps,
        total_upload_bps,
        download_limit_bps: session
            .ratelimits
            .get_download_bps()
            .map(|v| u64::from(v.get()))
            .unwrap_or(0),
        upload_limit_bps: session
            .ratelimits
            .get_upload_bps()
            .map(|v| u64::from(v.get()))
            .unwrap_or(0),
        dht_enabled: config.enable_dht,
        utp_enabled: config.enable_utp,
        lsd_enabled: config.enable_lsd,
        speed_history: telemetry.global_history.iter().copied().collect(),
        all_peers,
        all_countries,
        bandwidth: telemetry.bandwidth.summary(),
    }
}

fn parse_ip_from_addr(addr: &str) -> Option<IpAddr> {
    if let Ok(sock) = addr.parse::<SocketAddr>() {
        return Some(sock.ip());
    }
    if let Ok(ip) = addr.parse::<IpAddr>() {
        return Some(ip);
    }
    if let Some((host, _port)) = addr.rsplit_once(':') {
        let stripped = host.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = stripped.parse::<IpAddr>() {
            return Some(ip);
        }
    }
    None
}
