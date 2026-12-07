use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use serde::Serialize;
use tokio::io::AsyncWriteExt;

use crate::config;

const TORRSERVER_WIN_URL: &str =
    "https://github.com/YouROK/TorrServer/releases/latest/download/TorrServer-windows-amd64.exe";

#[derive(Default, Clone)]
struct InstallProgress {
    downloading: bool,
    progress_pct: u8,
    error: Option<String>,
}

static MANAGED_CHILD: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
static INSTALL_STATE: OnceLock<Mutex<InstallProgress>> = OnceLock::new();

fn child_lock() -> &'static Mutex<Option<Child>> {
    MANAGED_CHILD.get_or_init(|| Mutex::new(None))
}

fn install_lock() -> &'static Mutex<InstallProgress> {
    INSTALL_STATE.get_or_init(|| Mutex::new(InstallProgress::default()))
}

#[derive(Serialize)]
pub struct TorrServerStatusResp {
    pub installed: bool,
    pub running: bool,
    pub managed: bool,
    pub downloading: bool,
    pub progress_pct: u8,
    pub url: String,
    pub message: Option<String>,
}

pub fn binary_path() -> PathBuf {
    config::torrserver_dir().join("TorrServer-windows-amd64.exe")
}

pub fn is_installed() -> bool {
    let p = binary_path();
    p.is_file() && std::fs::metadata(&p).map(|m| m.len() > 1_000_000).unwrap_or(false)
}

fn is_managed_alive() -> bool {
    let mut guard = child_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(child) = guard.as_mut() {
        match child.try_wait() {
            Ok(None) => return true,
            _ => {
                *guard = None;
            }
        }
    }
    false
}

pub async fn check_echo(base_url: &str) -> bool {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return false;
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .build()
    else {
        return false;
    };
    match client.get(format!("{base}/echo")).send().await {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

pub async fn get_status(configured_url: &str) -> TorrServerStatusResp {
    let installed = is_installed();
    let managed = is_managed_alive();
    let prog = install_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let url = if configured_url.trim().is_empty() {
        "http://127.0.0.1:8090".to_string()
    } else {
        configured_url.trim().trim_end_matches('/').to_string()
    };
    let running = check_echo(&url).await;

    TorrServerStatusResp {
        installed,
        running,
        managed,
        downloading: prog.downloading,
        progress_pct: prog.progress_pct,
        url,
        message: prog.error,
    }
}

pub fn spawn_managed(port: u16) -> Result<(), String> {
    if is_managed_alive() {
        return Ok(());
    }
    let bin = binary_path();
    if !is_installed() {
        return Err("TorrServer бинарник не найден".to_string());
    }
    let dir = config::torrserver_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку TorrServer: {e}"))?;

    let mut cmd = Command::new(&bin);
    cmd.args(["-p", &port.to_string(), "-d", &dir.to_string_lossy()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить TorrServer: {e}"))?;
    let mut guard = child_lock().lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(child);
    Ok(())
}

pub async fn configure_ram_only(base_url: &str) {
    let base = base_url.trim().trim_end_matches('/');
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
    else {
        return;
    };
    let payload = serde_json::json!({
        "action": "set",
        "sets": {
            "CacheSize": 134217728u64,
            "ReaderReadAHead": 95,
            "PreloadCache": 50,
            "UseDisk": false,
            "RemoveCacheOnDrop": true
        }
    });
    let _ = client
        .post(format!("{base}/settings"))
        .json(&payload)
        .send()
        .await;
}

async fn download_binary() -> Result<(), String> {
    {
        let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
        if guard.downloading {
            return Err("Загрузка TorrServer уже выполняется".to_string());
        }
        guard.downloading = true;
        guard.progress_pct = 0;
        guard.error = None;
    }

    let res = download_binary_inner().await;

    let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
    guard.downloading = false;
    match &res {
        Ok(()) => {
            guard.progress_pct = 100;
            guard.error = None;
        }
        Err(err) => {
            guard.error = Some(err.clone());
        }
    }
    res
}

async fn download_binary_inner() -> Result<(), String> {
    let dir = config::torrserver_dir();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("Не удалось создать папку TorrServer: {e}"))?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent("AetherTorrent/3.2")
        .build()
        .map_err(|e| e.to_string())?;

    let mut resp = client
        .get(TORRSERVER_WIN_URL)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки TorrServer: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub вернул статус {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let part_path = dir.join("TorrServer-windows-amd64.exe.part");
    let final_path = binary_path();

    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("Ошибка записи файла: {e}"))?;

    let mut downloaded: u64 = 0;
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                if let Err(err) = file.write_all(&chunk).await {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    return Err(format!("Ошибка записи на диск: {err}"));
                }
                downloaded = downloaded.saturating_add(chunk.len() as u64);
                if total > 0 {
                    let pct = ((downloaded.saturating_mul(100)) / total).min(99) as u8;
                    let mut guard = install_lock().lock().unwrap_or_else(|e| e.into_inner());
                    guard.progress_pct = pct;
                }
            }
            Ok(None) => break,
            Err(err) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!("Сбой сети при скачивании TorrServer: {err}"));
            }
        }
    }

    if let Err(err) = file.flush().await {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(format!("Ошибка сброса буфера файла: {err}"));
    }
    drop(file);

    if final_path.exists() {
        let _ = tokio::fs::remove_file(&final_path).await;
    }
    tokio::fs::rename(&part_path, &final_path)
        .await
        .map_err(|e| format!("Не удалось переименовать TorrServer: {e}"))?;

    Ok(())
}

pub async fn ensure_installed_and_started(port: u16) -> Result<String, String> {
    let url = format!("http://127.0.0.1:{port}");
    if check_echo(&url).await {
        configure_ram_only(&url).await;
        return Ok(url);
    }

    if !is_installed() {
        download_binary().await?;
    }

    spawn_managed(port)?;

    for _ in 0..20 {
        if check_echo(&url).await {
            configure_ram_only(&url).await;
            return Ok(url);
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }

    Err("TorrServer запустился, но не отвечает на порту".to_string())
}

pub fn stop_managed() {
    let mut guard = child_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}
