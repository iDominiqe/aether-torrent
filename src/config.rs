use std::{num::NonZeroU32, path::PathBuf};

use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::error::AppError;

/// Persistent application settings stored in the user's configuration directory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub download_dir: PathBuf,
    pub language: String,
    pub theme: String,
    pub dark_mode: bool,
    pub glass_effect: bool,
    pub glass_opacity: f32,
    pub close_to_tray: bool,
    pub speed_profile: String,
    pub custom_download_kbps: u32,
    pub custom_upload_kbps: u32,
    pub gaming_download_kbps: u32,
    pub gaming_upload_kbps: u32,
    pub chart_style: String,
    pub progress_palette: String,
    pub custom_dl_start: String,
    pub custom_dl_mid: String,
    pub custom_dl_end: String,
    pub custom_seed_start: String,
    pub custom_seed_end: String,
    pub enable_dht: bool,
    pub enable_upnp: bool,
    pub enable_utp: bool,
    pub enable_lsd: bool,
    pub enable_extra_trackers: bool,
    pub max_peers_per_torrent: usize,
    pub listen_port: Option<u16>,
    pub confirm_delete: bool,
    pub watch_stream_mode: String,
    pub torrserver_url: String,
    pub lampac_url: String,
    pub jacred_url: String,
    pub tmdb_api_key: String,
    pub external_player: String,
    pub watch_auto_cleanup_temp: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            language: "en".to_string(),
            theme: "aether_dark".to_string(),
            dark_mode: true,
            glass_effect: true,
            glass_opacity: 0.82,
            close_to_tray: true,
            speed_profile: "unlimited".to_string(),
            custom_download_kbps: 0,
            custom_upload_kbps: 0,
            gaming_download_kbps: 2048,
            gaming_upload_kbps: 256,
            chart_style: "strings".to_string(),
            progress_palette: "cosmic".to_string(),
            custom_dl_start: "#a855f7".to_string(),
            custom_dl_mid: "#3b82f6".to_string(),
            custom_dl_end: "#22d3ee".to_string(),
            custom_seed_start: "#10b981".to_string(),
            custom_seed_end: "#34d399".to_string(),
            enable_dht: true,
            enable_upnp: true,
            enable_utp: true,
            enable_lsd: true,
            enable_extra_trackers: true,
            max_peers_per_torrent: 128,
            listen_port: Some(4240),
            confirm_delete: true,
            watch_stream_mode: "builtin".to_string(),
            torrserver_url: "http://127.0.0.1:8090".to_string(),
            lampac_url: String::new(),
            jacred_url: "https://jr.maxvol.pro".to_string(),
            tmdb_api_key: String::new(),
            external_player: "auto".to_string(),
            watch_auto_cleanup_temp: true,
        }
    }
}

impl AppConfig {
    /// Returns true if the currently selected theme has a dark palette.
    pub fn is_dark_theme(&self) -> bool {
        crate::themes::theme(&self.theme).map_or(self.theme != "flat_light", |theme| theme.dark)
    }

    /// Solid fallback background RGBA matching the selected theme (prevents white resize flicker).
    pub fn theme_solid_bg(&self) -> (u8, u8, u8, u8) {
        if let Some(theme) = crate::themes::theme(&self.theme) {
            let (r, g, b) = theme.background;
            return (r, g, b, 255);
        }
        match self.theme.as_str() {
            "new_year" => (8, 20, 24, 255),
            "flat_nord" => (30, 34, 42, 255),
            "flat_mocha" => (24, 24, 37, 255),
            "flat_solaris" => (16, 18, 20, 255),
            "flat_light" => (243, 245, 249, 255),
            _ => (7, 9, 15, 255),
        }
    }

    /// Computes effective download and upload limits in bytes/sec from `speed_profile`.
    pub fn effective_limits_bps(&self) -> (Option<NonZeroU32>, Option<NonZeroU32>) {
        let to_bps = |kbps: u32| -> Option<NonZeroU32> {
            NonZeroU32::new(kbps.saturating_mul(1024))
        };
        match self.speed_profile.as_str() {
            "gaming" => (
                to_bps(self.gaming_download_kbps),
                to_bps(self.gaming_upload_kbps),
            ),
            "stream" => (to_bps(8192), to_bps(1024)),
            "custom" => (
                to_bps(self.custom_download_kbps),
                to_bps(self.custom_upload_kbps),
            ),
            _ => (None, None),
        }
    }

    /// Loads configuration from disk, gracefully falling back to defaults if missing or invalid.
    pub fn load() -> Self {
        let Some(path) = config_file_path() else {
            return Self::default();
        };
        if !path.exists() {
            return Self::default();
        }

        match std::fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<Self>(&raw) {
                Ok(mut cfg) => {
                    if cfg.download_dir.as_os_str().is_empty() {
                        cfg.download_dir = default_download_dir();
                    }
                    if !matches!(cfg.language.as_str(), "en" | "ru" | "fr") {
                        cfg.language = "en".to_string();
                    }
                    if cfg.theme.trim().is_empty() {
                        cfg.theme = if cfg.dark_mode {
                            "aether_dark".to_string()
                        } else {
                            "flat_light".to_string()
                        };
                    }
                    cfg.dark_mode = cfg.is_dark_theme();
                    cfg.glass_opacity = cfg.glass_opacity.clamp(0.45, 0.98);
                    cfg.max_peers_per_torrent = cfg.max_peers_per_torrent.clamp(16, 512);
                    if cfg.jacred_url.trim().is_empty() || cfg.jacred_url.contains("jacred.xyz") {
                        cfg.jacred_url = "https://jr.maxvol.pro".to_string();
                    }
                    cfg
                }
                Err(err) => {
                    warn!(?path, error = %err, "Failed to parse config.json, using defaults");
                    Self::default()
                }
            },
            Err(err) => {
                warn!(?path, error = %err, "Failed to read config.json, using defaults");
                Self::default()
            }
        }
    }

    /// Saves configuration to disk.
    pub fn save(&self) -> Result<(), AppError> {
        let path = config_file_path().ok_or_else(|| {
            AppError::Config("Could not resolve system configuration directory".to_string())
        })?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Config(format!("failed to create directory: {e}")))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| AppError::Config(format!("failed to serialize JSON: {e}")))?;
        std::fs::write(&path, json)
            .map_err(|e| AppError::Config(format!("failed to write config file: {e}")))?;
        Ok(())
    }
}

/// Resolves the default user Downloads directory on Windows.
pub fn default_download_dir() -> PathBuf {
    if let Some(user_dirs) = UserDirs::new()
        && let Some(downloads) = user_dirs.download_dir()
    {
        return downloads.to_path_buf();
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads");
    }
    PathBuf::from("downloads")
}

/// Resolves the directory used by `librqbit` for JSON session persistence and DHT state.
pub fn session_persistence_dir() -> PathBuf {
    if let Some(dirs) = ProjectDirs::from("io", "aether", "AetherTorrent") {
        return dirs.data_local_dir().join("session");
    }
    PathBuf::from("aether-session")
}

/// Resolves the local GeoIP cache JSON file path.
pub fn geoip_cache_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("geoip_cache.json"))
}

/// Resolves the persistent bandwidth statistics ledger JSON path.
pub fn bandwidth_stats_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("bandwidth_stats.json"))
}

pub fn update_cache_dir() -> Option<PathBuf> {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.cache_dir().join("updates"))
}

/// Resolves a writable per-user WebView2 data folder (avoids Program Files permission errors).
pub fn webview_data_dir() -> Option<PathBuf> {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("webview2"))
}

/// Resolves the single-instance lock/port file path so `.torrent` / `magnet:` launches activate the running tray instance.
pub fn instance_port_file() -> Option<PathBuf> {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("instance.port"))
}

/// Resolves the directory used for the managed RAM-only TorrServer sidecar.
pub fn torrserver_dir() -> PathBuf {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("torrserver"))
        .unwrap_or_else(|| PathBuf::from("aether-torrserver"))
}

/// Resolves the temporary cache directory for auto-cleaned `librqbit` streams.
pub fn stream_cache_dir() -> PathBuf {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("stream_cache"))
        .unwrap_or_else(|| PathBuf::from("aether-stream-cache"))
}

/// Resolves the directory used for the built-in FFmpeg/FFprobe media engine.
pub fn ffmpeg_dir() -> PathBuf {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("ffmpeg"))
        .unwrap_or_else(|| PathBuf::from("aether-ffmpeg"))
}

/// Resolves the directory used for saved IPTV playlists and EPG data.
pub fn iptv_dir() -> PathBuf {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.data_local_dir().join("iptv"))
        .unwrap_or_else(|| PathBuf::from("aether-iptv"))
}

fn config_file_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "aether", "AetherTorrent")
        .map(|dirs| dirs.config_dir().join("config.json"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_json() {
        let cfg = AppConfig {
            download_dir: PathBuf::from(r"C:\Users\Tester\Downloads"),
            language: "fr".to_string(),
            theme: "new_year".to_string(),
            dark_mode: true,
            glass_effect: true,
            glass_opacity: 0.75,
            close_to_tray: true,
            speed_profile: "gaming".to_string(),
            custom_download_kbps: 4096,
            custom_upload_kbps: 512,
            gaming_download_kbps: 2048,
            gaming_upload_kbps: 256,
            chart_style: "aurora".to_string(),
            progress_palette: "festive".to_string(),
            enable_dht: true,
            enable_upnp: false,
            enable_utp: true,
            enable_lsd: true,
            enable_extra_trackers: true,
            max_peers_per_torrent: 160,
            listen_port: Some(51413),
            confirm_delete: true,
            ..Default::default()
        };
        let encoded = serde_json::to_string(&cfg).unwrap();
        let decoded: AppConfig = serde_json::from_str(&encoded).unwrap();
        assert_eq!(cfg, decoded);
        let (dl, ul) = decoded.effective_limits_bps();
        assert_eq!(dl.unwrap().get(), 2048 * 1024);
        assert_eq!(ul.unwrap().get(), 256 * 1024);
    }

    #[test]
    fn config_partial_json_uses_defaults() {
        let raw = r#"{"dark_mode": false, "theme": "flat_light"}"#;
        let decoded: AppConfig = serde_json::from_str(raw).unwrap();
        assert!(!decoded.is_dark_theme());
        assert_eq!(decoded.language, "en");
        assert_eq!(decoded.theme, "flat_light");
        assert!(decoded.glass_effect);
        assert!(decoded.close_to_tray);
        assert_eq!(decoded.speed_profile, "unlimited");
        assert_eq!(decoded.chart_style, "strings");
        assert_eq!(decoded.progress_palette, "cosmic");
        assert!(decoded.enable_utp);
        assert!(decoded.enable_lsd);
        assert!(decoded.enable_extra_trackers);
        assert_eq!(decoded.max_peers_per_torrent, 128);
        assert!((decoded.glass_opacity - 0.82).abs() < f32::EPSILON);
        assert!(decoded.enable_dht);
        assert!(decoded.confirm_delete);
        assert_eq!(decoded.listen_port, Some(4240));
    }
}
