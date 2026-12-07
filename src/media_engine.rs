use std::{
    path::{Path, PathBuf},
    pin::Pin,
    process::Stdio,
    sync::{Mutex, OnceLock, RwLock},
    task::{Context, Poll},
    time::Duration,
};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

use axum::{
    Json,
    body::Body,
    extract::Query,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWriteExt, ReadBuf};
use tokio::process::{Child, ChildStdout, Command};
use tokio_util::io::ReaderStream;
use tracing::{info, warn};

use crate::config;

const FFMPEG_ZIP_URL: &str =
    "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip";

#[derive(Default, Clone)]
struct InstallProgress {
    installing: bool,
    progress_pct: u8,
    error: Option<String>,
}

static INSTALL_STATE: OnceLock<Mutex<InstallProgress>> = OnceLock::new();
static HW_ENCODER_CACHE: OnceLock<RwLock<Option<(String, String)>>> = OnceLock::new();

fn install_lock() -> &'static Mutex<InstallProgress> {
    INSTALL_STATE.get_or_init(|| Mutex::new(InstallProgress::default()))
}

fn hw_cache_lock() -> &'static RwLock<Option<(String, String)>> {
    HW_ENCODER_CACHE.get_or_init(|| RwLock::new(None))
}

#[cfg(target_os = "windows")]
fn ffmpeg_exe_names() -> (&'static str, &'static str) {
    ("ffmpeg.exe", "ffprobe.exe")
}

#[cfg(not(target_os = "windows"))]
fn ffmpeg_exe_names() -> (&'static str, &'static str) {
    ("ffmpeg", "ffprobe")
}

/// Locates `(ffmpeg, ffprobe)` in managed app data, exe directory, or `PATH`.
pub fn find_ffmpeg_bins() -> Option<(PathBuf, PathBuf)> {
    let (ff_name, fp_name) = ffmpeg_exe_names();

    let managed = config::ffmpeg_dir();
    let m_ff = managed.join(ff_name);
    let m_fp = managed.join(fp_name);
    if m_ff.is_file() && m_fp.is_file() {
        return Some((m_ff, m_fp));
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let e_ff = dir.join(ff_name);
        let e_fp = dir.join(fp_name);
        if e_ff.is_file() && e_fp.is_file() {
            return Some((e_ff, e_fp));
        }
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let p_ff = dir.join(ff_name);
            let p_fp = dir.join(fp_name);
            if p_ff.is_file() && p_fp.is_file() {
                return Some((p_ff, p_fp));
            }
        }
    }

    None
}

pub(crate) fn apply_hidden_flags(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
}

async fn test_encoder(ffmpeg_bin: &Path, encoder: &str) -> bool {
    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args([
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "color=c=black:s=256x144:d=0.1",
        "-c:v",
        encoder,
        "-f",
        "null",
        "-",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    apply_hidden_flags(&mut cmd);

    match tokio::time::timeout(Duration::from_secs(5), cmd.status()).await {
        Ok(Ok(status)) => status.success(),
        _ => false,
    }
}

/// Probes and caches the best H.264 encoder (`nvenc` -> `qsv` -> `amf` -> `libx264`).
pub async fn detect_hw_encoder(ffmpeg_bin: &Path) -> (String, String) {
    if let Some(cached) = hw_cache_lock()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
    {
        return cached;
    }

    let candidates = [
        ("h264_nvenc", "GPU · NVENC"),
        ("h264_qsv", "GPU · QSV"),
        ("h264_amf", "GPU · AMF"),
    ];

    let mut chosen = ("libx264".to_string(), "CPU · x264".to_string());
    for (enc, label) in candidates {
        if test_encoder(ffmpeg_bin, enc).await {
            chosen = (enc.to_string(), label.to_string());
            break;
        }
    }

    info!(encoder = %chosen.0, "Selected built-in media transcode encoder");
    let mut guard = hw_cache_lock().write().unwrap_or_else(|e| e.into_inner());
    *guard = Some(chosen.clone());
    chosen
}

fn clear_hw_encoder_cache() {
    let mut guard = hw_cache_lock().write().unwrap_or_else(|e| e.into_inner());
    *guard = None;
}

#[derive(Serialize)]
pub struct EngineStatusResp {
    pub ok: bool,
    pub available: bool,
    pub installing: bool,
    pub progress_pct: u8,
    pub hw_encoder: String,
    pub hw_label: String,
    pub ffmpeg_path: String,
    pub message: Option<String>,
}

pub async fn watch_engine_status() -> Json<EngineStatusResp> {
    let prog = install_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    if let Some((ff, _fp)) = find_ffmpeg_bins() {
        let (hw_encoder, hw_label) = detect_hw_encoder(&ff).await;
        return Json(EngineStatusResp {
            ok: true,
            available: true,
            installing: prog.installing,
            progress_pct: prog.progress_pct,
            hw_encoder,
            hw_label,
            ffmpeg_path: ff.to_string_lossy().to_string(),
            message: prog.error,
        });
    }

    Json(EngineStatusResp {
        ok: true,
        available: false,
        installing: prog.installing,
        progress_pct: prog.progress_pct,
        hw_encoder: String::new(),
        hw_label: String::new(),
        ffmpeg_path: String::new(),
        message: prog.error,
    })
}

#[derive(Serialize)]
pub struct EngineInstallResp {
    pub ok: bool,
    pub status: String,
    pub message: Option<String>,
}

pub async fn watch_engine_install() -> Json<EngineInstallResp> {
    if find_ffmpeg_bins().is_some() {
        return Json(EngineInstallResp {
            ok: true,
            status: "already_installed".to_string(),
            message: None,
        });
    }

    {
        let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
        if guard.installing {
            return Json(EngineInstallResp {
                ok: true,
                status: "installing".to_string(),
                message: None,
            });
        }
        guard.installing = true;
        guard.progress_pct = 0;
        guard.error = None;
    }

    tokio::spawn(async {
        let res = download_and_extract_ffmpeg().await;
        let ok = {
            let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
            guard.installing = false;
            match res {
                Ok(()) => {
                    guard.progress_pct = 100;
                    guard.error = None;
                    true
                }
                Err(err) => {
                    warn!(error = %err, "Failed to install FFmpeg media engine");
                    guard.error = Some(err);
                    false
                }
            }
        };
        if ok {
            clear_hw_encoder_cache();
            if let Some((ff, _)) = find_ffmpeg_bins() {
                let _ = detect_hw_encoder(&ff).await;
            }
        }
    });

    Json(EngineInstallResp {
        ok: true,
        status: "installing".to_string(),
        message: None,
    })
}

async fn download_and_extract_ffmpeg() -> Result<(), String> {
    let dir = config::ffmpeg_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку для FFmpeg: {e}"))?;

    let zip_path = dir.join("ffmpeg-download.zip");
    let extract_dir = dir.join("tmp_extract");
    let _ = std::fs::remove_dir_all(&extract_dir);
    let _ = std::fs::remove_file(&zip_path);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent("AetherTorrent/3.2")
        .build()
        .map_err(|e| e.to_string())?;

    let mut resp = client
        .get(FFMPEG_ZIP_URL)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки FFmpeg: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} при загрузке FFmpeg", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&zip_path)
        .await
        .map_err(|e| format!("Ошибка записи архива FFmpeg: {e}"))?;

    let mut downloaded: u64 = 0;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Сбой загрузки FFmpeg: {e}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Ошибка сохранения на диск: {e}"))?;
        downloaded += chunk.len() as u64;
        if total > 0 {
            let pct = ((downloaded * 85) / total).min(85) as u8;
            let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
            guard.progress_pct = pct;
        }
    }
    file.flush()
        .await
        .map_err(|e| format!("Ошибка записи файла: {e}"))?;
    drop(file);

    {
        let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
        guard.progress_pct = 90;
    }

    let ps_script = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force; \
         Get-ChildItem -LiteralPath '{}' -Recurse -Include ffmpeg.exe,ffprobe.exe | \
         Copy-Item -Destination '{}' -Force",
        zip_path.to_string_lossy().replace('\'', "''"),
        extract_dir.to_string_lossy().replace('\'', "''"),
        extract_dir.to_string_lossy().replace('\'', "''"),
        dir.to_string_lossy().replace('\'', "''"),
    );

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &ps_script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    apply_hidden_flags(&mut cmd);

    let out = cmd
        .output()
        .await
        .map_err(|e| format!("Не удалось распаковать FFmpeg: {e}"))?;

    let _ = std::fs::remove_file(&zip_path);
    let _ = std::fs::remove_dir_all(&extract_dir);

    if !out.status.success() {
        let err_msg = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Ошибка распаковки FFmpeg: {err_msg}"));
    }

    if find_ffmpeg_bins().is_none() {
        return Err("Архив распакован, но ffmpeg.exe/ffprobe.exe не найдены".to_string());
    }

    Ok(())
}

fn is_local_host(host: &str) -> bool {
    let bare = host.split(':').next().unwrap_or(host);
    bare == "127.0.0.1" || bare.eq_ignore_ascii_case("localhost")
}

/// Validates and resolves a localhost-only media URL from either a relative `/api/...` path or full `http://127.0.0.1:...` URL.
fn resolve_local_media_url(raw: &str, headers: &HeaderMap) -> Result<String, (StatusCode, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Пустой URL потока".to_string()));
    }

    let full = if trimmed.starts_with('/') {
        let host = headers
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .filter(|h| is_local_host(h))
            .ok_or_else(|| {
                (
                    StatusCode::BAD_REQUEST,
                    "Некорректный Host для локального потока".to_string(),
                )
            })?;
        format!("http://{host}{trimmed}")
    } else {
        trimmed.to_string()
    };

    let parsed = url::Url::parse(&full)
        .map_err(|_| (StatusCode::BAD_REQUEST, "Некорректный URL потока".to_string()))?;

    let host = parsed.host_str().unwrap_or("");
    if parsed.scheme() != "http" || !is_local_host(host) {
        return Err((
            StatusCode::BAD_REQUEST,
            "Движок работает только с локальными HTTP-потоками".to_string(),
        ));
    }

    Ok(parsed.to_string())
}

#[derive(Deserialize)]
pub struct ProbeQuery {
    #[serde(default)]
    pub url: String,
}

#[derive(Serialize)]
pub struct ProbeAudioTrack {
    pub index: usize,
    pub codec: String,
    pub channels: u32,
    pub lang: String,
    pub title: String,
    pub label: String,
}

#[derive(Serialize)]
pub struct ProbeSubtitleTrack {
    pub index: usize,
    pub codec: String,
    pub lang: String,
    pub title: String,
    pub label: String,
}

#[derive(Serialize)]
pub struct ProbeResp {
    pub ok: bool,
    pub available: bool,
    pub duration: f64,
    pub format_name: String,
    pub video_codec: String,
    pub width: u32,
    pub height: u32,
    pub pix_fmt: String,
    pub can_copy_video: bool,
    pub needs_remux: bool,
    pub hw_encoder: String,
    pub hw_label: String,
    pub audio_tracks: Vec<ProbeAudioTrack>,
    pub subtitle_tracks: Vec<ProbeSubtitleTrack>,
    pub message: Option<String>,
}

fn empty_probe_resp(available: bool, message: Option<String>) -> ProbeResp {
    ProbeResp {
        ok: true,
        available,
        duration: 0.0,
        format_name: String::new(),
        video_codec: String::new(),
        width: 0,
        height: 0,
        pix_fmt: String::new(),
        can_copy_video: false,
        needs_remux: false,
        hw_encoder: String::new(),
        hw_label: String::new(),
        audio_tracks: Vec::new(),
        subtitle_tracks: Vec::new(),
        message,
    }
}

fn format_track_label(
    index: usize,
    lang: &str,
    title: &str,
    codec: &str,
    channels: Option<u32>,
) -> String {
    let lang_up = if lang.is_empty() || lang == "und" {
        format!("Трек {}", index + 1)
    } else {
        lang.to_ascii_uppercase()
    };
    let mut parts = vec![lang_up];
    if !title.is_empty() {
        parts.push(title.to_string());
    }
    let ch_str = match channels {
        Some(6) => " 5.1".to_string(),
        Some(8) => " 7.1".to_string(),
        Some(2) => " 2.0".to_string(),
        Some(1) => " 1.0".to_string(),
        Some(n) if n > 0 => format!(" {n}ch"),
        _ => String::new(),
    };
    let tech = format!("{}{}", codec.to_ascii_uppercase(), ch_str);
    if !codec.is_empty() {
        parts.push(format!("({tech})"));
    }
    parts.join(" · ")
}

fn is_text_subtitle_codec(codec: &str) -> bool {
    matches!(
        codec.to_ascii_lowercase().as_str(),
        "subrip" | "srt" | "ass" | "ssa" | "webvtt" | "mov_text" | "text"
    )
}

pub async fn watch_probe(headers: HeaderMap, Query(query): Query<ProbeQuery>) -> Response {
    let resolved_url = match resolve_local_media_url(&query.url, &headers) {
        Ok(u) => u,
        Err((code, msg)) => {
            return (code, Json(empty_probe_resp(true, Some(msg)))).into_response();
        }
    };

    let Some((ff_bin, fp_bin)) = find_ffmpeg_bins() else {
        return Json(empty_probe_resp(
            false,
            Some("Встроенный движок FFmpeg не установлен".to_string()),
        ))
        .into_response();
    };

    let (hw_encoder, hw_label) = detect_hw_encoder(&ff_bin).await;

    let mut cmd = Command::new(&fp_bin);
    cmd.args([
        "-v",
        "quiet",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        "-analyzeduration",
        "4000000",
        "-probesize",
        "5000000",
        &resolved_url,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    apply_hidden_flags(&mut cmd);

    let output = match tokio::time::timeout(Duration::from_secs(15), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => out,
        Ok(Ok(_)) => {
            return Json(empty_probe_resp(
                true,
                Some("Не удалось проанализировать медиапоток".to_string()),
            ))
            .into_response();
        }
        _ => {
            return Json(empty_probe_resp(
                true,
                Some("Таймаут анализа медиапотока".to_string()),
            ))
            .into_response();
        }
    };

    let val: serde_json::Value = match serde_json::from_slice(&output.stdout) {
        Ok(v) => v,
        Err(_) => {
            return Json(empty_probe_resp(
                true,
                Some("Ошибка разбора данных ffprobe".to_string()),
            ))
            .into_response();
        }
    };

    let format_name = val
        .get("format")
        .and_then(|f| f.get("format_name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let duration = val
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| v.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| v.as_f64()))
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(0.0);

    let streams = val
        .get("streams")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut video_codec = String::new();
    let mut width = 0u32;
    let mut height = 0u32;
    let mut pix_fmt = String::new();
    let mut audio_tracks = Vec::new();
    let mut subtitle_tracks = Vec::new();
    let mut sub_stream_idx = 0usize;

    for st in streams {
        let kind = st
            .get("codec_type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let codec = st
            .get("codec_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let tags = st.get("tags");
        let lang = tags
            .and_then(|t| t.get("language").or_else(|| t.get("LANGUAGE")))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let title = tags
            .and_then(|t| t.get("title").or_else(|| t.get("TITLE")))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();

        match kind {
            "video" => {
                // Skip attached cover art pictures inside MKV/MP4.
                let is_pic = st
                    .get("disposition")
                    .and_then(|d| d.get("attached_pic"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    == 1;
                if video_codec.is_empty() && !is_pic {
                    video_codec = codec;
                    width = st.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    height = st.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    pix_fmt = st
                        .get("pix_fmt")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                }
            }
            "audio" => {
                let idx = audio_tracks.len();
                let channels = st.get("channels").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let label = format_track_label(idx, &lang, &title, &codec, Some(channels));
                audio_tracks.push(ProbeAudioTrack {
                    index: idx,
                    codec,
                    channels,
                    lang,
                    title,
                    label,
                });
            }
            "subtitle" => {
                // FFmpeg `-map 0:s:N` indexes across ALL subtitle streams in order, including bitmap ones.
                let cur_sub_idx = sub_stream_idx;
                sub_stream_idx += 1;
                if is_text_subtitle_codec(&codec) {
                    let label = format_track_label(subtitle_tracks.len(), &lang, &title, &codec, None);
                    subtitle_tracks.push(ProbeSubtitleTrack {
                        index: cur_sub_idx,
                        codec,
                        lang,
                        title,
                        label,
                    });
                }
            }
            _ => {}
        }
    }

    let can_copy_video =
        video_codec == "h264" && matches!(pix_fmt.as_str(), "" | "yuv420p" | "yuvj420p");

    let native_container =
        format_name.contains("mp4") || format_name.contains("webm") || format_name.contains("mov");
    let native_video = matches!(video_codec.as_str(), "h264" | "vp8" | "vp9" | "av1")
        && (video_codec != "h264" || can_copy_video);
    let first_audio_ok = audio_tracks.first().is_none_or(|a| {
        matches!(a.codec.as_str(), "aac" | "mp3" | "opus" | "vorbis")
    });
    let can_direct_play =
        native_container && native_video && audio_tracks.len() <= 1 && first_audio_ok;

    Json(ProbeResp {
        ok: true,
        available: true,
        duration,
        format_name,
        video_codec,
        width,
        height,
        pix_fmt,
        can_copy_video,
        needs_remux: !can_direct_play,
        hw_encoder,
        hw_label,
        audio_tracks,
        subtitle_tracks,
        message: None,
    })
    .into_response()
}

#[derive(Deserialize)]
pub struct TranscodeQuery {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub audio: usize,
    #[serde(default)]
    pub start: f64,
    #[serde(default = "default_vcopy")]
    pub vcopy: u8,
    #[serde(default)]
    pub max_h: u32,
}

fn default_vcopy() -> u8 {
    1
}

/// Streams `ChildStdout` while keeping the `Child` alive until the HTTP response stream drops.
struct ChildStdoutReader {
    _child: Child,
    stdout: ChildStdout,
}

impl AsyncRead for ChildStdoutReader {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stdout).poll_read(cx, buf)
    }
}

/// Spawns `cmd` with piped stdout and streams fragmented MP4 bytes, killing the child immediately when dropped.
pub(crate) fn stream_child_mp4(mut cmd: Command) -> Response {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    apply_hidden_flags(&mut cmd);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Не удалось запустить FFmpeg: {err}"),
            )
                .into_response();
        }
    };

    let Some(stdout) = child.stdout.take() else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Отсутствует stdout у процесса FFmpeg",
        )
            .into_response();
    };

    let reader = ChildStdoutReader {
        _child: child,
        stdout,
    };
    let stream = ReaderStream::with_capacity(reader, 64 * 1024);

    let mut out = Response::new(Body::from_stream(stream));
    *out.status_mut() = StatusCode::OK;
    out.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("video/mp4"),
    );
    out.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    out
}

pub(crate) fn push_hw_encoder_args(args: &mut Vec<String>, encoder: &str) {
    match encoder {
        "h264_nvenc" => {
            args.extend([
                "-c:v".to_string(),
                "h264_nvenc".to_string(),
                "-preset".to_string(),
                "p4".to_string(),
                "-rc".to_string(),
                "vbr".to_string(),
                "-cq".to_string(),
                "22".to_string(),
                "-b:v".to_string(),
                "0".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
        }
        "h264_qsv" => {
            args.extend([
                "-c:v".to_string(),
                "h264_qsv".to_string(),
                "-preset".to_string(),
                "veryfast".to_string(),
                "-global_quality".to_string(),
                "23".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
        }
        "h264_amf" => {
            args.extend([
                "-c:v".to_string(),
                "h264_amf".to_string(),
                "-quality".to_string(),
                "speed".to_string(),
                "-qp_i".to_string(),
                "22".to_string(),
                "-qp_p".to_string(),
                "22".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
        }
        _ => {
            args.extend([
                "-c:v".to_string(),
                "libx264".to_string(),
                "-preset".to_string(),
                "ultrafast".to_string(),
                "-crf".to_string(),
                "22".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
        }
    }
}

pub async fn watch_transcode(
    headers: HeaderMap,
    Query(query): Query<TranscodeQuery>,
) -> Response {
    let resolved_url = match resolve_local_media_url(&query.url, &headers) {
        Ok(u) => u,
        Err((code, msg)) => return (code, msg).into_response(),
    };

    let Some((ff_bin, _fp_bin)) = find_ffmpeg_bins() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Встроенный движок FFmpeg не установлен",
        )
            .into_response();
    };

    let start = if query.start.is_finite() && query.start > 0.0 {
        query.start
    } else {
        0.0
    };
    let max_h = match query.max_h {
        480 | 720 | 1080 => query.max_h,
        _ => 0,
    };
    let use_copy = query.vcopy == 1 && max_h == 0;

    let mut args: Vec<String> = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-fflags".to_string(),
        "+genpts+discardcorrupt".to_string(),
    ];

    if start > 0.5 {
        args.push("-ss".to_string());
        args.push(format!("{start:.3}"));
    }

    args.push("-i".to_string());
    args.push(resolved_url);
    args.push("-map".to_string());
    args.push("0:v:0".to_string());
    args.push("-map".to_string());
    args.push(format!("0:a:{}?", query.audio));
    args.push("-sn".to_string());

    if use_copy {
        args.push("-c:v".to_string());
        args.push("copy".to_string());
    } else {
        let (encoder, _) = detect_hw_encoder(&ff_bin).await;
        if max_h > 0 {
            args.push("-vf".to_string());
            args.push(format!("scale=-2:'min(ih,{max_h})',format=yuv420p"));
        }
        push_hw_encoder_args(&mut args, &encoder);
    }

    args.extend([
        "-c:a".to_string(),
        "aac".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        "-b:a".to_string(),
        "192k".to_string(),
        "-af".to_string(),
        "aresample=async=1:first_pts=0".to_string(),
        "-f".to_string(),
        "mp4".to_string(),
        "-movflags".to_string(),
        "frag_keyframe+empty_moov+default_base_moof".to_string(),
        "-reset_timestamps".to_string(),
        "1".to_string(),
        "pipe:1".to_string(),
    ]);

    let mut cmd = Command::new(&ff_bin);
    cmd.args(&args);
    stream_child_mp4(cmd)
}

#[derive(Deserialize)]
pub struct EmbeddedSubQuery {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sub_idx: usize,
    #[serde(default)]
    pub offset: f64,
}

pub async fn watch_embedded_sub(
    headers: HeaderMap,
    Query(query): Query<EmbeddedSubQuery>,
) -> Response {
    let resolved_url = match resolve_local_media_url(&query.url, &headers) {
        Ok(u) => u,
        Err((code, msg)) => return (code, msg).into_response(),
    };

    let Some((ff_bin, _fp_bin)) = find_ffmpeg_bins() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "Встроенный движок FFmpeg не установлен",
        )
            .into_response();
    };

    let mut cmd = Command::new(&ff_bin);
    cmd.args([
        "-v",
        "error",
        "-i",
        &resolved_url,
        "-map",
        &format!("0:s:{}", query.sub_idx),
        "-f",
        "webvtt",
        "pipe:1",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    apply_hidden_flags(&mut cmd);

    let output = match tokio::time::timeout(Duration::from_secs(20), cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => out,
        _ => {
            return (
                StatusCode::BAD_GATEWAY,
                "Не удалось извлечь встроенные субтитры",
            )
                .into_response();
        }
    };

    let raw_vtt = String::from_utf8_lossy(&output.stdout).to_string();
    let vtt = shift_vtt_timestamps(&raw_vtt, query.offset);

    let mut out = Response::new(Body::from(vtt));
    *out.status_mut() = StatusCode::OK;
    out.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/vtt; charset=utf-8"),
    );
    out.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    out
}

fn parse_vtt_time(token: &str) -> Option<f64> {
    let clean = token.trim().replace(',', ".");
    let parts: Vec<&str> = clean.split(':').collect();
    match parts.len() {
        2 => {
            let m: f64 = parts[0].parse().ok()?;
            let s: f64 = parts[1].parse().ok()?;
            Some(m * 60.0 + s)
        }
        3 => {
            let h: f64 = parts[0].parse().ok()?;
            let m: f64 = parts[1].parse().ok()?;
            let s: f64 = parts[2].parse().ok()?;
            Some(h * 3600.0 + m * 60.0 + s)
        }
        _ => None,
    }
}

fn format_vtt_time(sec: f64) -> String {
    let clamped = sec.max(0.0);
    let total_ms = (clamped * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

/// Shifts WebVTT cue timestamps backwards by `offset_sec` for transcoded seek alignment.
pub fn shift_vtt_timestamps(vtt: &str, offset_sec: f64) -> String {
    if !offset_sec.is_finite() || offset_sec <= 0.05 {
        return vtt.to_string();
    }

    let normalized = vtt.replace("\r\n", "\n");
    let mut out = String::with_capacity(normalized.len());
    let mut skip_cue_body = false;

    for line in normalized.lines() {
        if let Some((left, right)) = line.split_once("-->") {
            let right_trimmed = right.trim_start();
            let mut right_parts = right_trimmed.splitn(2, char::is_whitespace);
            let end_tok = right_parts.next().unwrap_or("");
            let settings = right_parts.next().unwrap_or("").trim();

            if let (Some(start_s), Some(end_s)) =
                (parse_vtt_time(left), parse_vtt_time(end_tok))
            {
                let shifted_end = end_s - offset_sec;
                if shifted_end <= 0.0 {
                    skip_cue_body = true;
                    continue;
                }
                skip_cue_body = false;
                let shifted_start = (start_s - offset_sec).max(0.0);
                out.push_str(&format_vtt_time(shifted_start));
                out.push_str(" --> ");
                out.push_str(&format_vtt_time(shifted_end));
                if !settings.is_empty() {
                    out.push(' ');
                    out.push_str(settings);
                }
                out.push('\n');
                continue;
            }
        }

        if skip_cue_body {
            if line.trim().is_empty() {
                skip_cue_body = false;
            }
            continue;
        }

        out.push_str(line);
        out.push('\n');
    }

    out
}
