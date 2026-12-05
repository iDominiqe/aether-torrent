use std::{
    collections::HashSet,
    net::SocketAddr,
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use eframe::egui;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListenerMode,
    ListenerOptions, Session, SessionOptions, SessionPersistenceConfig, TorrentStatsState,
    api::TorrentIdOrHash,
};
use tokio::sync::{mpsc, watch};
use tracing::{error, info, warn};

use crate::{
    config::{AppConfig, session_persistence_dir},
    error::AppError,
    models::{
        EngineSnapshot, TorrentFileView, TorrentItemView, TorrentStatusKind, compute_eta_seconds,
    },
};

/// Commands sent from the UI thread to the background BitTorrent session actor.
#[derive(Debug)]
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
    Shutdown,
}

/// Asynchronous notifications sent from the engine back to the UI.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    Toast { message: String, is_error: bool },
}

/// Handle held by the `eframe::App` to communicate with the Tokio BitTorrent runtime.
pub struct EngineHandle {
    runtime: Option<tokio::runtime::Runtime>,
    cmd_tx: mpsc::UnboundedSender<EngineCommand>,
    snapshot_rx: watch::Receiver<EngineSnapshot>,
    event_rx: mpsc::UnboundedReceiver<EngineEvent>,
}

impl EngineHandle {
    /// Spawns a multi-threaded Tokio runtime and starts the `librqbit` session in the background.
    pub fn start(config: AppConfig, ctx: egui::Context) -> Result<Self, AppError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .thread_name("ferrite-rt")
            .build()
            .map_err(|e| AppError::SessionInit(format!("не удалось запустить Tokio runtime: {e}")))?;

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (snapshot_tx, snapshot_rx) = watch::channel(EngineSnapshot {
            dht_enabled: config.enable_dht,
            ..Default::default()
        });
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        runtime.spawn(async move {
            run_session_loop(config, ctx, cmd_rx, snapshot_tx, event_tx).await;
        });

        Ok(Self {
            runtime: Some(runtime),
            cmd_tx,
            snapshot_rx,
            event_rx,
        })
    }

    pub fn send(&self, cmd: EngineCommand) {
        if let Err(err) = self.cmd_tx.send(cmd) {
            warn!(error = %err, "Failed to send command to BitTorrent engine");
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        self.snapshot_rx.borrow().clone()
    }

    pub fn poll_events(&mut self) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            events.push(ev);
        }
        events
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

async fn run_session_loop(
    config: AppConfig,
    ctx: egui::Context,
    mut cmd_rx: mpsc::UnboundedReceiver<EngineCommand>,
    snapshot_tx: watch::Sender<EngineSnapshot>,
    event_tx: mpsc::UnboundedSender<EngineEvent>,
) {
    if let Err(err) = tokio::fs::create_dir_all(&config.download_dir).await {
        warn!(path = ?config.download_dir, error = %err, "Could not ensure default download dir");
    }
    let persistence_dir = session_persistence_dir();
    if let Err(err) = tokio::fs::create_dir_all(&persistence_dir).await {
        warn!(path = ?persistence_dir, error = %err, "Could not ensure session persistence dir");
    }

    let session = match init_session(&config, &persistence_dir, &event_tx).await {
        Ok(s) => s,
        Err(err) => {
            let msg = err.user_message();
            error!(error = %msg, "BitTorrent session initialization failed");
            let _ = snapshot_tx.send(EngineSnapshot {
                ready: false,
                init_error: Some(msg.clone()),
                dht_enabled: config.enable_dht,
                ..Default::default()
            });
            let _ = event_tx.send(EngineEvent::Toast {
                message: msg,
                is_error: true,
            });
            ctx.request_repaint();
            return;
        }
    };

    info!("librqbit session initialized successfully");
    let initial = build_snapshot(&session, config.enable_dht);
    let _ = snapshot_tx.send(initial);
    ctx.request_repaint();

    let mut ticker = tokio::time::interval(Duration::from_millis(250));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                if matches!(cmd, EngineCommand::Shutdown) {
                    info!("Shutting down librqbit session");
                    session.cancellation_token().cancel();
                    break;
                }
                handle_command(&session, cmd, &event_tx).await;
                let snap = build_snapshot(&session, config.enable_dht);
                let _ = snapshot_tx.send(snap);
                ctx.request_repaint();
            }
            _ = ticker.tick() => {
                let snap = build_snapshot(&session, config.enable_dht);
                let has_active = snap.torrents.iter().any(|t| {
                    matches!(
                        t.status,
                        TorrentStatusKind::Initializing
                            | TorrentStatusKind::Downloading
                            | TorrentStatusKind::Seeding
                    )
                });
                let _ = snapshot_tx.send(snap);
                if has_active {
                    ctx.request_repaint();
                }
            }
        }
    }
}

async fn init_session(
    config: &AppConfig,
    persistence_dir: &std::path::Path,
    event_tx: &mpsc::UnboundedSender<EngineEvent>,
) -> Result<Arc<Session>, AppError> {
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
            mode: ListenerMode::TcpAndUtp,
            listen_addr: SocketAddr::from(([0, 0, 0, 0], port)),
            enable_upnp_port_forwarding: config.enable_upnp,
            ..Default::default()
        }),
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
            let _ = event_tx.send(EngineEvent::Toast {
                message: format!(
                    "Порт {desired_port} занят — выбран автоматический сетевой порт"
                ),
                is_error: false,
            });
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
    event_tx: &mpsc::UnboundedSender<EngineEvent>,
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
                Ok(resp) => emit_add_response_toast(resp, event_tx),
                Err(err) => emit_error(AppError::TorrentAdd(format!("{err:#}")), event_tx),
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
                    Ok(resp) => emit_add_response_toast(resp, event_tx),
                    Err(err) => emit_error(AppError::TorrentAdd(format!("{err:#}")), event_tx),
                }
            }
            Err(source) => emit_error(
                AppError::TorrentRead {
                    path: path.display().to_string(),
                    source,
                },
                event_tx,
            ),
        },
        EngineCommand::Pause(id) => {
            let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
                emit_error(
                    AppError::TorrentAction("торрент не найден в сессии".to_string()),
                    event_tx,
                );
                return;
            };
            if let Err(err) = session.pause(&handle).await {
                emit_error(
                    AppError::TorrentAction(format!("не удалось поставить на паузу: {err:#}")),
                    event_tx,
                );
            }
        }
        EngineCommand::Resume(id) => {
            let Some(handle) = session.get(TorrentIdOrHash::Id(id)) else {
                emit_error(
                    AppError::TorrentAction("торрент не найден в сессии".to_string()),
                    event_tx,
                );
                return;
            };
            if let Err(err) = session.unpause(&handle).await {
                emit_error(
                    AppError::TorrentAction(format!("не удалось возобновить загрузку: {err:#}")),
                    event_tx,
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
                    let _ = event_tx.send(EngineEvent::Toast {
                        message: msg.to_string(),
                        is_error: false,
                    });
                }
                Err(err) => emit_error(
                    AppError::TorrentAction(format!("не удалось удалить торрент: {err:#}")),
                    event_tx,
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
                    event_tx,
                );
                return;
            };
            if let Err(err) = session.update_only_files(&handle, &included_indices).await {
                emit_error(
                    AppError::TorrentAction(format!(
                        "не удалось обновить выбор файлов: {err:#}"
                    )),
                    event_tx,
                );
            }
        }
        EngineCommand::Shutdown => {}
    }
}

fn emit_add_response_toast(
    resp: AddTorrentResponse,
    event_tx: &mpsc::UnboundedSender<EngineEvent>,
) {
    match resp {
        AddTorrentResponse::Added(id, handle) => {
            let name = handle
                .name()
                .unwrap_or_else(|| format!("Торрент #{id}"));
            let _ = event_tx.send(EngineEvent::Toast {
                message: format!("Добавлен: {name}"),
                is_error: false,
            });
        }
        AddTorrentResponse::AlreadyManaged(id, handle) => {
            let name = handle
                .name()
                .unwrap_or_else(|| format!("Торрент #{id}"));
            let _ = event_tx.send(EngineEvent::Toast {
                message: format!("Торрент уже в списке: {name}"),
                is_error: false,
            });
        }
        AddTorrentResponse::ListOnly(_) => {}
    }
}

fn emit_error(err: AppError, event_tx: &mpsc::UnboundedSender<EngineEvent>) {
    let msg = err.user_message();
    warn!(error = %msg, "Engine action error");
    let _ = event_tx.send(EngineEvent::Toast {
        message: msg,
        is_error: true,
    });
}

fn build_snapshot(session: &Session, dht_enabled: bool) -> EngineSnapshot {
    let mut torrents = session.with_torrents(|iter| {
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

            let progress_fraction = if stats.total_bytes == 0 {
                if stats.finished { 1.0 } else { 0.0 }
            } else {
                (stats.progress_bytes as f64 / stats.total_bytes as f64).clamp(0.0, 1.0) as f32
            };

            let eta_seconds = compute_eta_seconds(
                stats.total_bytes.saturating_sub(stats.progress_bytes),
                download_speed_bps,
            );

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

            TorrentItemView {
                id,
                info_hash: handle.shared().info_hash.as_string(),
                name,
                output_folder: handle
                    .output_folder()
                    .to_string_lossy()
                    .into_owned(),
                status,
                error_message: stats.error,
                progress_bytes: stats.progress_bytes,
                total_bytes: stats.total_bytes,
                uploaded_bytes: stats.uploaded_bytes,
                progress_fraction,
                download_speed_bps,
                upload_speed_bps,
                eta_seconds,
                peers_live,
                peers_seen,
                peers_seeders,
                total_pieces,
                finished: stats.finished,
                files,
            }
        })
        .collect::<Vec<_>>()
    });

    torrents.sort_by_key(|t| t.id);

    let total_download_bps = torrents
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.download_speed_bps));
    let total_upload_bps = torrents
        .iter()
        .fold(0u64, |acc, t| acc.saturating_add(t.upload_speed_bps));

    EngineSnapshot {
        ready: true,
        init_error: None,
        torrents,
        total_download_bps,
        total_upload_bps,
        dht_enabled,
    }
}
