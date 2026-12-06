use std::{
    ffi::OsString,
    io::Read,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use reqwest::{Client, StatusCode, redirect::Policy};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

const REPOSITORY: &str = "https://github.com/iDominiqe/aether-torrent";
const LATEST_RELEASE: &str =
    "https://api.github.com/repos/iDominiqe/aether-torrent/releases/latest";
const MAX_INSTALLER_BYTES: u64 = 128 * 1024 * 1024;
const MAX_RELEASE_BYTES: usize = 1024 * 1024;
const CHECK_CACHE: Duration = Duration::from_secs(120);
const AUTOMATIC_CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

static CHECK_RESULT: tokio::sync::Mutex<Option<(Instant, UpdateCheckResult)>> =
    tokio::sync::Mutex::const_new(None);
static INSTALL_STATUS: Mutex<InstallStatus> = Mutex::new(InstallStatus {
    attempt: 0,
    phase: InstallPhase::Idle,
});

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub can_install: bool,
    pub notes: String,
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum InstallPhase {
    Idle,
    Downloading { bytes: u64, total: u64 },
    Ready,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallStatus {
    attempt: u64,
    #[serde(flatten)]
    phase: InstallPhase,
}

pub fn install_status() -> InstallStatus {
    INSTALL_STATUS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn begin_install(attempt: u64) -> bool {
    let mut status = INSTALL_STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(
        status.phase,
        InstallPhase::Downloading { .. } | InstallPhase::Ready
    ) {
        return false;
    }
    *status = InstallStatus {
        attempt,
        phase: InstallPhase::Downloading { bytes: 0, total: 0 },
    };
    true
}

pub fn set_install_status(phase: InstallPhase) {
    INSTALL_STATUS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .phase = phase;
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

struct Release {
    version: Version,
    page: String,
    notes: String,
    installer: Option<Installer>,
}

struct Installer {
    url: String,
    size: u64,
    digest: String,
}

struct InstallTarget {
    directory: PathBuf,
    all_users: bool,
}

#[derive(Debug)]
pub struct PreparedInstaller {
    file: PathBuf,
    digest: String,
    directory: PathBuf,
    all_users: bool,
    launched: bool,
}

impl Drop for PreparedInstaller {
    fn drop(&mut self) {
        if !self.launched {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

impl PreparedInstaller {
    pub fn launch(mut self) -> Result<()> {
        // Keep the validated file open without write/delete sharing until CreateProcess returns.
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(1); // FILE_SHARE_READ
        }
        let mut file = options.open(&self.file).context("open staged installer")?;
        let mut hash = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        loop {
            let size = file.read(&mut buffer).context("recheck staged installer")?;
            if size == 0 {
                break;
            }
            hash.update(&buffer[..size]);
        }
        ensure!(
            hex::encode(hash.finalize()) == self.digest,
            "staged installer changed"
        );

        let mut destination = OsString::from("/DIR=");
        destination.push(&self.directory);
        std::process::Command::new(&self.file)
            .args(["/SP-", "/SILENT", "/NORESTART", "/NOCLOSEAPPLICATIONS"])
            .arg(if self.all_users {
                "/ALLUSERS"
            } else {
                "/CURRENTUSER"
            })
            .arg(format!("/AETHERUPDATEPID={}", std::process::id()))
            .arg(destination)
            .spawn()
            .context("start Aether Setup")?;
        self.launched = true;
        Ok(())
    }
}

fn current_version() -> Result<Version> {
    Version::parse(env!("CARGO_PKG_VERSION")).context("parse the app version")
}

fn client(policy: Policy, duration: Duration) -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("AetherTorrent/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(20))
        .timeout(duration)
        .redirect(policy)
        .build()?)
}

fn parse_release(raw: GitHubRelease) -> Result<Release> {
    ensure!(
        !raw.draft && !raw.prerelease,
        "expected a stable public release"
    );
    let version = Version::parse(raw.tag_name.strip_prefix('v').unwrap_or(&raw.tag_name))?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "expected a stable version tag"
    );
    let filename = format!("Aether-Setup-{version}-x86-x64.exe");
    let url = format!("{REPOSITORY}/releases/download/{}/{filename}", raw.tag_name);
    let installer = raw.assets.into_iter().find_map(|asset| {
        let digest = asset.digest.as_deref()?.strip_prefix("sha256:")?;
        (asset.name == filename
            && asset.browser_download_url == url
            && (1..=MAX_INSTALLER_BYTES).contains(&asset.size)
            && digest.len() == 64
            && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| Installer {
            url: asset.browser_download_url,
            size: asset.size,
            digest: digest.to_ascii_lowercase(),
        })
    });
    Ok(Release {
        version,
        page: format!("{REPOSITORY}/releases/tag/{}", raw.tag_name),
        notes: raw.body.unwrap_or_default().chars().take(12_000).collect(),
        installer,
    })
}

async fn fetch_release() -> Result<Option<Release>> {
    let mut response = client(Policy::none(), Duration::from_secs(12))?
        .get(LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    response = response.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= MAX_RELEASE_BYTES,
            "release metadata too large"
        );
        bytes.extend_from_slice(&chunk);
    }
    parse_release(serde_json::from_slice(&bytes)?).map(Some)
}

pub async fn check_for_updates() -> UpdateCheckResult {
    let mut cache = CHECK_RESULT.lock().await;
    if let Some((checked, result)) = cache.as_ref()
        && checked.elapsed()
            < if result.is_error {
                Duration::from_secs(10)
            } else {
                CHECK_CACHE
            }
    {
        return result.clone();
    }
    let mut result = UpdateCheckResult {
        current_version: env!("CARGO_PKG_VERSION").into(),
        latest_version: None,
        update_available: false,
        release_url: format!("{REPOSITORY}/releases"),
        can_install: false,
        notes: String::new(),
        is_error: false,
    };
    match fetch_release().await {
        Ok(Some(release)) => {
            result.update_available =
                current_version().is_ok_and(|current| release.version > current);
            result.latest_version = Some(release.version.to_string());
            result.release_url = release.page;
            result.notes = release.notes;
            result.can_install = result.update_available
                && release.installer.is_some()
                && install_target().is_some();
        }
        Ok(None) => {}
        Err(err) => {
            tracing::warn!(error = %err, "Aether update check failed");
            result.is_error = true;
        }
    }
    *cache = Some((Instant::now(), result.clone()));
    result
}

fn automatic_check_timer() -> tokio::time::Interval {
    let mut timer = tokio::time::interval(AUTOMATIC_CHECK_INTERVAL);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    timer
}

pub async fn run_automatic_checks(mut on_check: impl FnMut(UpdateCheckResult) -> bool) {
    let mut timer = automatic_check_timer();
    loop {
        timer.tick().await;
        let result = check_for_updates().await;
        tracing::debug!(available = result.update_available, "Automatic Aether update check completed");
        if !on_check(result) {
            break;
        }
    }
}

fn download_redirects() -> Policy {
    Policy::custom(|attempt| {
        let url = attempt.url();
        let trusted = matches!(
            url.host_str(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        );
        if attempt.previous().len() > 5
            || !trusted
            || url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            attempt.error("unexpected installer redirect")
        } else {
            attempt.follow()
        }
    })
}

async fn write_verified<R>(
    mut next: R,
    mut file: tokio::fs::File,
    expected: &Installer,
    progress: impl Fn(u64),
) -> Result<()>
where
    R: AsyncChunkSource,
{
    let mut written = 0;
    let mut hash = Sha256::new();
    while let Some(chunk) = next.next().await? {
        written += chunk.len() as u64;
        ensure!(
            written <= expected.size,
            "installer exceeds advertised size"
        );
        file.write_all(&chunk).await?;
        hash.update(&chunk);
        progress(written);
    }
    ensure!(
        written == expected.size,
        "installer download was incomplete"
    );
    ensure!(
        hex::encode(hash.finalize()) == expected.digest,
        "installer checksum mismatch"
    );
    file.sync_all().await?;
    Ok(())
}

trait AsyncChunkSource {
    async fn next(&mut self) -> Result<Option<axum::body::Bytes>>;
}

impl AsyncChunkSource for reqwest::Response {
    async fn next(&mut self) -> Result<Option<axum::body::Bytes>> {
        Ok(self.chunk().await?)
    }
}

pub async fn prepare_update(requested: &str) -> Result<PreparedInstaller> {
    let target = install_target().context("Aether is not running from an installed copy")?;
    let release = fetch_release()
        .await?
        .context("no published Aether release")?;
    ensure!(
        release.version == Version::parse(requested)? && release.version > current_version()?,
        "the selected update is no longer current"
    );
    let asset = release
        .installer
        .context("no verified installer for this release")?;

    let response = client(download_redirects(), Duration::from_secs(300))?
        .get(&asset.url)
        .send()
        .await?
        .error_for_status()?;
    if let Some(size) = response.content_length() {
        ensure!(size == asset.size, "installer content length changed");
    }

    let root = crate::config::update_cache_dir().context("no local update cache")?;
    tokio::fs::create_dir_all(&root).await?;
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let file = root.join(format!(
        "AetherUpdate-{}-{timestamp}.exe",
        std::process::id()
    ));
    let output = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
        .await?;
    let prepared = PreparedInstaller {
        file,
        digest: asset.digest.clone(),
        directory: target.directory,
        all_users: target.all_users,
        launched: false,
    };
    set_install_status(InstallPhase::Downloading {
        bytes: 0,
        total: asset.size,
    });
    write_verified(response, output, &asset, |bytes| {
        set_install_status(InstallPhase::Downloading {
            bytes,
            total: asset.size,
        });
    })
    .await?;
    Ok(prepared)
}

pub fn cleanup_update_cache() {
    let Some(root) = crate::config::update_cache_dir() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Some(stamp) = name
            .strip_prefix("AetherUpdate-")
            .and_then(|s| s.strip_suffix(".exe"))
        else {
            continue;
        };
        if stamp
            .split_once('-')
            .is_some_and(|(pid, time)| pid.parse::<u32>().is_ok() && time.parse::<u128>().is_ok())
        {
            // Setup may still be finishing after a successful restart. Windows then keeps it locked.
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(windows)]
fn install_target() -> Option<InstallTarget> {
    use std::{os::windows::ffi::OsStringExt, ptr};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };

    let executable = std::env::current_exe().ok()?;
    if !executable
        .file_name()?
        .to_str()?
        .eq_ignore_ascii_case("aether-torrent.exe")
    {
        return None;
    }
    let running = executable.parent()?.canonicalize().ok()?;
    let key: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8D6B9E17-4A2B-4E12-A9C4-281F0B5F7A10}_is1"
        .encode_utf16().chain([0]).collect();
    let value: Vec<u16> = "InstallLocation".encode_utf16().chain([0]).collect();
    for (hive, all_users) in [(HKEY_CURRENT_USER, false), (HKEY_LOCAL_MACHINE, true)] {
        let mut data = vec![0u16; 32768];
        let mut len = (data.len() * 2) as u32;
        // SAFETY: NUL-terminated keys, and the byte count matches the writable UTF-16 buffer.
        let status = unsafe {
            RegGetValueW(
                hive,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                data.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if status != 0 {
            continue;
        }
        let end = data
            .iter()
            .position(|&value| value == 0)
            .unwrap_or(data.len());
        let directory = PathBuf::from(OsString::from_wide(&data[..end]));
        if directory.canonicalize().ok().as_deref() == Some(running.as_path()) {
            return Some(InstallTarget {
                directory,
                all_users,
            });
        }
    }
    None
}

#[cfg(not(windows))]
fn install_target() -> Option<InstallTarget> {
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::collections::VecDeque;

    use axum::body::Bytes;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn automatic_check_runs_at_launch_and_every_hour() {
        let start = tokio::time::Instant::now();
        let mut timer = automatic_check_timer();
        for hour in 0..3 {
            assert_eq!(timer.tick().await, start + Duration::from_secs(hour * 3600));
        }
    }

    fn published_release() -> GitHubRelease {
        GitHubRelease {
            tag_name: "v3.1.0".to_owned(),
            body: Some("Theme improvements".to_owned()),
            draft: false,
            prerelease: false,
            assets: vec![GitHubAsset {
                name: "Aether-Setup-3.1.0-x86-x64.exe".to_owned(),
                browser_download_url: format!(
                    "{REPOSITORY}/releases/download/v3.1.0/Aether-Setup-3.1.0-x86-x64.exe"
                ),
                size: 12,
                digest: Some(format!("sha256:{}", "a".repeat(64))),
            }],
        }
    }

    #[test]
    fn selects_only_the_verified_installer_for_the_release() {
        let release = parse_release(published_release()).unwrap();
        assert!(release.version > Version::parse("3.0.0").unwrap());
        assert!(release.installer.is_some());

        let mut release = published_release();
        release.assets[0].browser_download_url = "https://example.com/Aether-Setup.exe".into();
        assert!(parse_release(release).unwrap().installer.is_none());

        let mut release = published_release();
        release.assets[0].digest = None;
        assert!(parse_release(release).unwrap().installer.is_none());

        let mut release = published_release();
        release.assets[0].size = MAX_INSTALLER_BYTES + 1;
        assert!(parse_release(release).unwrap().installer.is_none());
    }

    #[test]
    fn ignores_drafts_and_invalid_or_unstable_versions() {
        let mut release = published_release();
        release.draft = true;
        assert!(parse_release(release).is_err());
        let mut release = published_release();
        release.tag_name = "v3.1.0-rc.1".into();
        assert!(parse_release(release).is_err());
        let mut release = published_release();
        release.tag_name = "nightly".into();
        assert!(parse_release(release).is_err());
    }

    impl AsyncChunkSource for VecDeque<Bytes> {
        async fn next(&mut self) -> Result<Option<Bytes>> {
            Ok(self.pop_front())
        }
    }

    #[tokio::test]
    async fn verifies_complete_downloads_and_rejects_corrupt_or_truncated_payloads() {
        let data = b"Aether Setup";
        let manifest = Installer {
            url: String::new(),
            size: data.len() as u64,
            digest: hex::encode(Sha256::digest(data)),
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        for (index, bytes) in [
            &data[..],
            &data[..data.len() - 1],
            &b"Aether Stup!"[..],
            &b"Aether Setup Plus"[..],
        ]
        .into_iter()
        .enumerate()
        {
            let temporary = PreparedInstaller {
                file: std::env::temp_dir().join(format!("aether-test-{stamp}-{index}.exe")),
                digest: String::new(),
                directory: PathBuf::new(),
                all_users: false,
                launched: false,
            };
            let output = tokio::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary.file)
                .await
                .unwrap();
            let chunks = bytes
                .chunks(3)
                .map(Bytes::copy_from_slice)
                .collect::<VecDeque<_>>();
            let result = write_verified(chunks, output, &manifest, |_| {}).await;
            assert_eq!(result.is_ok(), index == 0, "case {index}: {result:?}");
            let path = temporary.file.clone();
            drop(temporary);
            assert!(!path.exists(), "staging file leaked");
        }
    }
}
