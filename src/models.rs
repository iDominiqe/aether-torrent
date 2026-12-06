use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// High-level status of a torrent suitable for serialization to the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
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

/// Resolved geographical location for a peer IP address.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GeoLocation {
    pub country_code: String,
    pub country_name: String,
    pub city: String,
    pub isp: String,
}

impl GeoLocation {
    pub fn pending() -> Self {
        Self {
            country_code: "..".to_string(),
            country_name: "Определяется...".to_string(),
            city: String::new(),
            isp: String::new(),
        }
    }

    pub fn local() -> Self {
        Self {
            country_code: "LAN".to_string(),
            country_name: "Локальная сеть".to_string(),
            city: String::new(),
            isp: "LAN".to_string(),
        }
    }

    pub fn unknown() -> Self {
        Self {
            country_code: "UN".to_string(),
            country_name: "Неизвестно".to_string(),
            city: String::new(),
            isp: String::new(),
        }
    }
}

/// Snapshot of a connected live peer.
#[derive(Debug, Clone, Serialize)]
pub struct PeerItemView {
    pub addr: String,
    pub ip: String,
    pub country_code: String,
    pub country_name: String,
    pub city: String,
    pub isp: String,
    pub client_name: String,
    pub protocol: &'static str,
    pub fetched_bytes: u64,
    pub uploaded_bytes: u64,
    pub download_speed_bps: u64,
    pub upload_speed_bps: u64,
}

/// Aggregated traffic metrics per country for the Sankey & Node-Topology charts.
#[derive(Debug, Clone, Serialize)]
pub struct CountryTrafficView {
    pub country_code: String,
    pub country_name: String,
    pub peer_count: usize,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub download_speed_bps: u64,
    pub upload_speed_bps: u64,
    pub share_fraction: f32,
    pub sample_ips: Vec<String>,
}

/// Single point on the real-time transfer speed timeline.
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct SpeedPoint {
    pub down_bps: u64,
    pub up_bps: u64,
}

/// Details of an individual file inside a torrent.
#[derive(Debug, Clone, Serialize)]
pub struct TorrentFileView {
    pub index: usize,
    pub name: String,
    pub length: u64,
    pub downloaded_bytes: u64,
    pub included: bool,
}

/// Snapshot view of a single torrent sent from the async engine to the WebView UI.
#[derive(Debug, Clone, Serialize)]
pub struct TorrentItemView {
    pub id: usize,
    pub info_hash: String,
    pub name: String,
    pub output_folder: String,
    pub status: TorrentStatusKind,
    pub status_label: &'static str,
    pub error_message: Option<String>,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub progress_fraction: f32,
    pub download_speed_bps: u64,
    pub upload_speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub eta_label: String,
    pub peers_live: u32,
    pub peers_seen: u32,
    pub peers_seeders: u32,
    pub total_pieces: u32,
    pub finished: bool,
    pub files: Vec<TorrentFileView>,
    pub peers: Vec<PeerItemView>,
    pub countries: Vec<CountryTrafficView>,
    pub speed_history: Vec<SpeedPoint>,
}

/// Single daily bandwidth entry for the 30-day usage chart.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DailyBandwidthPoint {
    pub date: String,
    pub down_bytes: u64,
    pub up_bytes: u64,
}

/// Aggregated traffic metrics across Today, Week (7d), Month (30d), and All-Time.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BandwidthSummaryView {
    pub today_down_bytes: u64,
    pub today_up_bytes: u64,
    pub week_down_bytes: u64,
    pub week_up_bytes: u64,
    pub month_down_bytes: u64,
    pub month_up_bytes: u64,
    pub all_time_down_bytes: u64,
    pub all_time_up_bytes: u64,
    pub daily_series: Vec<DailyBandwidthPoint>,
}

/// Snapshot of the whole BitTorrent session.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EngineSnapshot {
    pub ready: bool,
    pub init_error: Option<String>,
    pub timestamp_ms: u64,
    pub torrents: Vec<TorrentItemView>,
    pub total_download_bps: u64,
    pub total_upload_bps: u64,
    pub download_limit_bps: u64,
    pub upload_limit_bps: u64,
    pub dht_enabled: bool,
    pub utp_enabled: bool,
    pub lsd_enabled: bool,
    pub speed_history: Vec<SpeedPoint>,
    pub all_peers: Vec<PeerItemView>,
    pub all_countries: Vec<CountryTrafficView>,
    pub bandwidth: BandwidthSummaryView,
}

/// Transient toast notification queued for the frontend.
#[derive(Debug, Clone, Serialize)]
pub struct ToastNotification {
    pub message: String,
    pub is_error: bool,
}

/// Groups live peers by country and calculates normalized traffic shares.
pub fn aggregate_countries(peers: &[PeerItemView]) -> Vec<CountryTrafficView> {
    if peers.is_empty() {
        return Vec::new();
    }

    struct Acc {
        country_code: String,
        country_name: String,
        peer_count: usize,
        downloaded_bytes: u64,
        uploaded_bytes: u64,
        download_speed_bps: u64,
        upload_speed_bps: u64,
        sample_ips: Vec<String>,
    }

    let mut map: HashMap<(String, String), Acc> = HashMap::new();
    for peer in peers {
        let key = (peer.country_code.clone(), peer.country_name.clone());
        let entry = map.entry(key).or_insert_with(|| Acc {
            country_code: peer.country_code.clone(),
            country_name: peer.country_name.clone(),
            peer_count: 0,
            downloaded_bytes: 0,
            uploaded_bytes: 0,
            download_speed_bps: 0,
            upload_speed_bps: 0,
            sample_ips: Vec::new(),
        });
        entry.peer_count = entry.peer_count.saturating_add(1);
        entry.downloaded_bytes = entry.downloaded_bytes.saturating_add(peer.fetched_bytes);
        entry.uploaded_bytes = entry.uploaded_bytes.saturating_add(peer.uploaded_bytes);
        entry.download_speed_bps = entry
            .download_speed_bps
            .saturating_add(peer.download_speed_bps);
        entry.upload_speed_bps = entry
            .upload_speed_bps
            .saturating_add(peer.upload_speed_bps);
        if entry.sample_ips.len() < 3 && !entry.sample_ips.contains(&peer.ip) {
            entry.sample_ips.push(peer.ip.clone());
        }
    }

    let total_speed: u64 = map.values().fold(0u64, |acc, v| {
        acc.saturating_add(v.download_speed_bps.saturating_add(v.upload_speed_bps))
    });
    let total_bytes: u64 = map.values().fold(0u64, |acc, v| {
        acc.saturating_add(v.downloaded_bytes.saturating_add(v.uploaded_bytes))
    });
    let total_peers: usize = map.values().map(|v| v.peer_count).sum();

    let mut result: Vec<CountryTrafficView> = map
        .into_values()
        .map(|acc| {
            let combined_speed = acc.download_speed_bps.saturating_add(acc.upload_speed_bps);
            let combined_bytes = acc.downloaded_bytes.saturating_add(acc.uploaded_bytes);
            let share_fraction = if total_speed > 0 {
                combined_speed as f32 / total_speed as f32
            } else if total_bytes > 0 {
                combined_bytes as f32 / total_bytes as f32
            } else if total_peers > 0 {
                acc.peer_count as f32 / total_peers as f32
            } else {
                0.0
            };
            CountryTrafficView {
                country_code: acc.country_code,
                country_name: acc.country_name,
                peer_count: acc.peer_count,
                downloaded_bytes: acc.downloaded_bytes,
                uploaded_bytes: acc.uploaded_bytes,
                download_speed_bps: acc.download_speed_bps,
                upload_speed_bps: acc.upload_speed_bps,
                share_fraction: share_fraction.clamp(0.0, 1.0),
                sample_ips: acc.sample_ips,
            }
        })
        .collect();

    result.sort_by(|a, b| {
        b.share_fraction
            .total_cmp(&a.share_fraction)
            .then_with(|| {
                (b.downloaded_bytes.saturating_add(b.uploaded_bytes))
                    .cmp(&a.downloaded_bytes.saturating_add(a.uploaded_bytes))
            })
            .then_with(|| b.peer_count.cmp(&a.peer_count))
    });

    result
}

/// Formats estimated remaining download time.
pub fn format_eta(eta_seconds: Option<u64>, status: TorrentStatusKind, finished: bool) -> String {
    if finished || status == TorrentStatusKind::Seeding {
        return "Готово".to_string();
    }
    if status == TorrentStatusKind::Paused {
        return "Пауза".to_string();
    }
    if status == TorrentStatusKind::Error {
        return "Ошибка".to_string();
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
        return Ok(format!(
            "magnet:?xt=urn:btih:{}",
            trimmed.to_ascii_lowercase()
        ));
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
    fn formats_eta_cleanly() {
        assert_eq!(format_eta(None, TorrentStatusKind::Downloading, false), "∞");
        assert_eq!(
            format_eta(Some(45), TorrentStatusKind::Downloading, false),
            "45 сек"
        );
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

    #[test]
    fn aggregates_countries_by_speed_and_bytes() {
        let peers = vec![
            PeerItemView {
                addr: "1.1.1.1:51413".into(),
                ip: "1.1.1.1".into(),
                country_code: "DE".into(),
                country_name: "Германия".into(),
                city: "Франкфурт".into(),
                isp: "Hetzner".into(),
                client_name: "qBittorrent".into(),
                protocol: "TCP",
                fetched_bytes: 300,
                uploaded_bytes: 0,
                download_speed_bps: 3000,
                upload_speed_bps: 0,
            },
            PeerItemView {
                addr: "2.2.2.2:51413".into(),
                ip: "2.2.2.2".into(),
                country_code: "DE".into(),
                country_name: "Германия".into(),
                city: "Берлин".into(),
                isp: "Hetzner".into(),
                client_name: "Transmission".into(),
                protocol: "uTP",
                fetched_bytes: 100,
                uploaded_bytes: 0,
                download_speed_bps: 1000,
                upload_speed_bps: 0,
            },
            PeerItemView {
                addr: "3.3.3.3:51413".into(),
                ip: "3.3.3.3".into(),
                country_code: "NL".into(),
                country_name: "Нидерланды".into(),
                city: "Амстердам".into(),
                isp: "LeaseWeb".into(),
                client_name: "Deluge".into(),
                protocol: "TCP",
                fetched_bytes: 500,
                uploaded_bytes: 0,
                download_speed_bps: 4000,
                upload_speed_bps: 0,
            },
        ];

        let agg = aggregate_countries(&peers);
        assert_eq!(agg.len(), 2);
        assert!((agg[0].share_fraction - 0.5).abs() < 0.001);
        assert!((agg[1].share_fraction - 0.5).abs() < 0.001);
        assert_eq!(agg[0].downloaded_bytes + agg[1].downloaded_bytes, 900);
    }
}
