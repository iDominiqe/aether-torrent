use std::time::Duration;

use serde::{Deserialize, Serialize};

const GITHUB_RELEASES_LATEST_URL: &str =
    "https://api.github.com/repos/iDominiqe/ferrite-torrent/releases/latest";

/// Result of checking GitHub Releases for a newer Ferrite Torrent version.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub installer_url: Option<String>,
    pub notes: String,
    pub message: String,
    pub is_error: bool,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Checks GitHub Releases API asynchronously without ever panicking.
pub async fn check_for_updates() -> UpdateCheckResult {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let fallback_url = "https://github.com/iDominiqe/ferrite-torrent/releases".to_string();

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent(format!("FerriteTorrent/{current}"))
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            return UpdateCheckResult {
                current_version: current,
                latest_version: None,
                update_available: false,
                release_url: fallback_url,
                installer_url: None,
                notes: String::new(),
                message: format!("Не удалось инициализировать HTTP-клиент: {err}"),
                is_error: true,
            };
        }
    };

    let resp = match client.get(GITHUB_RELEASES_LATEST_URL).send().await {
        Ok(r) => r,
        Err(err) => {
            return UpdateCheckResult {
                current_version: current,
                latest_version: None,
                update_available: false,
                release_url: fallback_url,
                installer_url: None,
                notes: String::new(),
                message: format!("Нет связи с GitHub: {err}"),
                is_error: true,
            };
        }
    };

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return UpdateCheckResult {
            current_version: current.clone(),
            latest_version: Some(current),
            update_available: false,
            release_url: fallback_url,
            installer_url: None,
            notes: String::new(),
            message: "Установлена актуальная версия.".to_string(),
            is_error: false,
        };
    }

    if !resp.status().is_success() {
        let code = resp.status();
        return UpdateCheckResult {
            current_version: current,
            latest_version: None,
            update_available: false,
            release_url: fallback_url,
            installer_url: None,
            notes: String::new(),
            message: format!("GitHub ответил со статусом {code}"),
            is_error: true,
        };
    }

    match resp.json::<GitHubRelease>().await {
        Ok(rel) => {
            let latest_clean = rel.tag_name.trim().trim_start_matches('v').to_string();
            let update_available = is_newer_version(&current, &latest_clean);
            let installer_url = rel
                .assets
                .into_iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
                .map(|a| a.browser_download_url);
            let message = if update_available {
                format!("Доступна новая версия v{latest_clean}!")
            } else {
                format!("У вас актуальная версия (v{current}).")
            };
            UpdateCheckResult {
                current_version: current,
                latest_version: Some(latest_clean),
                update_available,
                release_url: rel.html_url,
                installer_url,
                notes: rel.body,
                message,
                is_error: false,
            }
        }
        Err(err) => UpdateCheckResult {
            current_version: current,
            latest_version: None,
            update_available: false,
            release_url: fallback_url,
            installer_url: None,
            notes: String::new(),
            message: format!("Не удалось разобрать ответ GitHub: {err}"),
            is_error: true,
        },
    }
}

/// Compares two semantic version strings (e.g., `"1.0.0"` vs `"1.1.0"`).
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let parse_tuple = |v: &str| -> (u64, u64, u64) {
        let clean = v.trim().trim_start_matches('v').split('-').next().unwrap_or("");
        let mut parts = clean.split('.').map(|s| s.parse::<u64>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse_tuple(latest) > parse_tuple(current)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_cleanly() {
        assert!(is_newer_version("1.0.0", "1.0.1"));
        assert!(is_newer_version("1.0.0", "v1.1.0"));
        assert!(is_newer_version("1.2.9", "2.0.0"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("1.2.0", "1.1.9"));
    }
}
