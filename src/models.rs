use std::time::Instant;

use crate::error::AppError;

/// Filter tabs shown in the left sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterCategory {
    #[default]
    All,
    Active,
    Completed,
    Paused,
    Errored,
}

impl FilterCategory {
    pub const ALL_VARIANTS: [Self; 5] = [
        Self::All,
        Self::Active,
        Self::Completed,
        Self::Paused,
        Self::Errored,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Все",
            Self::Active => "Активные",
            Self::Completed => "Завершённые",
            Self::Paused => "На паузе",
            Self::Errored => "Ошибки",
        }
    }

    pub fn matches(self, item: &TorrentItemView) -> bool {
        match self {
            Self::All => true,
            Self::Active => matches!(
                item.status,
                TorrentStatusKind::Initializing | TorrentStatusKind::Downloading | TorrentStatusKind::Seeding
            ),
            Self::Completed => item.finished && item.status != TorrentStatusKind::Error,
            Self::Paused => item.status == TorrentStatusKind::Paused,
            Self::Errored => item.status == TorrentStatusKind::Error,
        }
    }
}

/// High-level status of a torrent suitable for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TorrentStatusKind {
    Initializing,
    Downloading,
    Seeding,
    Paused,
    Error,
}

impl TorrentStatusKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Initializing => "Метаданные...",
            Self::Downloading => "Скачивание",
            Self::Seeding => "Раздача",
            Self::Paused => "Пауза",
            Self::Error => "Ошибка",
        }
    }
}

/// Details of an individual file inside a torrent.
#[derive(Debug, Clone)]
pub struct TorrentFileView {
    pub index: usize,
    pub name: String,
    pub length: u64,
    pub downloaded_bytes: u64,
    pub included: bool,
}

impl TorrentFileView {
    pub fn progress_fraction(&self) -> f32 {
        if self.length == 0 {
            return if self.included { 1.0 } else { 0.0 };
        }
        (self.downloaded_bytes as f64 / self.length as f64).clamp(0.0, 1.0) as f32
    }
}

/// Snapshot view of a single torrent sent from the async engine to the UI.
#[derive(Debug, Clone)]
pub struct TorrentItemView {
    pub id: usize,
    pub info_hash: String,
    pub name: String,
    pub output_folder: String,
    pub status: TorrentStatusKind,
    pub error_message: Option<String>,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub progress_fraction: f32,
    pub download_speed_bps: u64,
    pub upload_speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub peers_live: u32,
    pub peers_seen: u32,
    pub peers_seeders: u32,
    pub total_pieces: u32,
    pub finished: bool,
    pub files: Vec<TorrentFileView>,
}

/// Snapshot of the whole BitTorrent session.
#[derive(Debug, Clone, Default)]
pub struct EngineSnapshot {
    pub ready: bool,
    pub init_error: Option<String>,
    pub torrents: Vec<TorrentItemView>,
    pub total_download_bps: u64,
    pub total_upload_bps: u64,
    pub dht_enabled: bool,
}

/// Transient toast notification displayed at the bottom-right corner.
#[derive(Debug, Clone)]
pub struct ToastNotification {
    pub message: String,
    pub is_error: bool,
    pub created_at: Instant,
}

/// Formats a byte count into human-readable binary units in Russian.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const TB: f64 = 1024.0 * 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if b < MB {
        format!("{:.1} КБ", b / KB)
    } else if b < GB {
        format!("{:.1} МБ", b / MB)
    } else if b < TB {
        format!("{:.2} ГБ", b / GB)
    } else {
        format!("{:.2} ТБ", b / TB)
    }
}

/// Formats transfer speed in bytes per second.
pub fn format_speed(bytes_per_sec: u64) -> String {
    format!("{}/с", format_bytes(bytes_per_sec))
}

/// Formats estimated remaining download time.
pub fn format_eta(eta_seconds: Option<u64>, status: TorrentStatusKind, finished: bool) -> String {
    if finished || status == TorrentStatusKind::Seeding {
        return "Готово".to_string();
    }
    if status == TorrentStatusKind::Paused {
        return "Пауза".to_string();
    }
    let Some(secs) = eta_seconds else {
        return "∞".to_string();
    };
    if secs == 0 {
        return "< 1 сек".to_string();
    }
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let rem_secs = secs % 60;

    if hours >= 24 {
        let days = hours / 24;
        let rem_hours = hours % 24;
        format!("{days} д {rem_hours} ч")
    } else if hours > 0 {
        format!("{hours} ч {minutes} мин")
    } else if minutes > 0 {
        format!("{minutes} мин {rem_secs} сек")
    } else {
        format!("{rem_secs} сек")
    }
}

/// Computes ETA in seconds from remaining bytes and current download speed.
pub fn compute_eta_seconds(remaining_bytes: u64, download_speed_bps: u64) -> Option<u64> {
    if remaining_bytes == 0 {
        return Some(0);
    }
    if download_speed_bps == 0 {
        return None;
    }
    Some(remaining_bytes / download_speed_bps)
}

/// Validates and normalizes user-entered magnet links, HTTP(S) `.torrent` URLs, or 40-char info-hashes.
pub fn validate_magnet_or_url(input: &str) -> Result<String, AppError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput(
            "Введите magnet-ссылку, URL торрента или 40-символьный info-hash".to_string(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("magnet:?") {
        if !lower.contains("xt=urn:btih:") && !lower.contains("xt=urn:btmh:") {
            return Err(AppError::InvalidInput(
                "Magnet-ссылка должна содержать параметр xt=urn:btih:...".to_string(),
            ));
        }
        return Ok(trimmed.to_string());
    }

    if lower.starts_with("http://") || lower.starts_with("https://") {
        if trimmed.len() <= 10 {
            return Err(AppError::InvalidInput(
                "Указана слишком короткая HTTP(S)-ссылка".to_string(),
            ));
        }
        return Ok(trimmed.to_string());
    }

    if trimmed.len() == 40 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(format!("magnet:?xt=urn:btih:{}", trimmed.to_ascii_lowercase()));
    }

    Err(AppError::InvalidInput(
        "Ожидается ссылка вида magnet:?xt=urn:btih:..., http(s)://... или 40-символьный hex info-hash".to_string(),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn formats_byte_units_cleanly() {
        assert_eq!(format_bytes(0), "0 Б");
        assert_eq!(format_bytes(512), "512 Б");
        assert_eq!(format_bytes(1536), "1.5 КБ");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 МБ");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 ГБ");
    }

    #[test]
    fn formats_speed_and_eta() {
        assert_eq!(format_speed(2048), "2.0 КБ/с");
        assert_eq!(format_eta(None, TorrentStatusKind::Downloading, false), "∞");
        assert_eq!(format_eta(Some(45), TorrentStatusKind::Downloading, false), "45 сек");
        assert_eq!(
            format_eta(Some(125), TorrentStatusKind::Downloading, false),
            "2 мин 5 сек"
        );
        assert_eq!(
            format_eta(Some(3720), TorrentStatusKind::Downloading, false),
            "1 ч 2 мин"
        );
        assert_eq!(
            format_eta(None, TorrentStatusKind::Seeding, true),
            "Готово"
        );
    }

    #[test]
    fn validates_magnet_and_hash_inputs() {
        let magnet = "  magnet:?xt=urn:btih:08ada5a7a6183aae1e09d831df6748d566095a10&dn=Sintel  ";
        assert!(validate_magnet_or_url(magnet).is_ok());

        let hash = "08ADA5A7A6183AAE1E09D831DF6748D566095A10";
        assert_eq!(
            validate_magnet_or_url(hash).unwrap(),
            "magnet:?xt=urn:btih:08ada5a7a6183aae1e09d831df6748d566095a10"
        );

        assert!(validate_magnet_or_url("").is_err());
        assert!(validate_magnet_or_url("magnet:?dn=MissingHash").is_err());
        assert!(validate_magnet_or_url("ftp://example.com/file.torrent").is_err());
    }
}
