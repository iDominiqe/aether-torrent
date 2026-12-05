use std::path::PathBuf;

use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::error::AppError;

/// Persistent application settings stored in the user's configuration directory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub download_dir: PathBuf,
    pub dark_mode: bool,
    pub glass_effect: bool,
    pub glass_opacity: f32,
    pub enable_dht: bool,
    pub enable_upnp: bool,
    pub enable_utp: bool,
    pub enable_lsd: bool,
    pub enable_extra_trackers: bool,
    pub max_peers_per_torrent: usize,
    pub listen_port: Option<u16>,
    pub confirm_delete: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            dark_mode: true,
            glass_effect: true,
            glass_opacity: 0.82,
            enable_dht: true,
            enable_upnp: true,
            enable_utp: true,
            enable_lsd: true,
            enable_extra_trackers: true,
            max_peers_per_torrent: 128,
            listen_port: Some(4240),
            confirm_delete: true,
        }
    }
}

impl AppConfig {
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
                    cfg.glass_opacity = cfg.glass_opacity.clamp(0.50, 0.98);
                    cfg.max_peers_per_torrent = cfg.max_peers_per_torrent.clamp(16, 512);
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
            AppError::Config("Не удалось определить системную папку конфигурации".to_string())
        })?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::Config(format!("не удалось создать папку: {e}")))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| AppError::Config(format!("не удалось сериализовать JSON: {e}")))?;
        std::fs::write(&path, json)
            .map_err(|e| AppError::Config(format!("не удалось записать файл: {e}")))?;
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
    if let Some(dirs) = ProjectDirs::from("io", "ferrite", "FerriteTorrent") {
        return dirs.data_local_dir().join("session");
    }
    PathBuf::from("ferrite-session")
}

/// Resolves the local GeoIP cache JSON file path.
pub fn geoip_cache_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "ferrite", "FerriteTorrent")
        .map(|dirs| dirs.data_local_dir().join("geoip_cache.json"))
}

fn config_file_path() -> Option<PathBuf> {
    ProjectDirs::from("io", "ferrite", "FerriteTorrent")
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
            dark_mode: false,
            glass_effect: true,
            glass_opacity: 0.75,
            enable_dht: true,
            enable_upnp: false,
            enable_utp: true,
            enable_lsd: true,
            enable_extra_trackers: true,
            max_peers_per_torrent: 160,
            listen_port: Some(51413),
            confirm_delete: true,
        };
        let encoded = serde_json::to_string(&cfg).unwrap();
        let decoded: AppConfig = serde_json::from_str(&encoded).unwrap();
        assert_eq!(cfg, decoded);
    }

    #[test]
    fn config_partial_json_uses_defaults() {
        let raw = r#"{"dark_mode": false}"#;
        let decoded: AppConfig = serde_json::from_str(raw).unwrap();
        assert!(!decoded.dark_mode);
        assert!(decoded.glass_effect);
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
