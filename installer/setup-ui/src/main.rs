#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use directories::ProjectDirs;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::{Deserialize, Serialize};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::run_return::EventLoopExtRunReturn,
    window::{Icon, Window, WindowBuilder},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    Globalization::GetUserDefaultUILanguage,
    Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute},
    System::{
        Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW},
        Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    },
    UI::{
        Controls::{
            MARGINS, SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWCAPTION,
            WTNCA_NODRAWICON, WTNCA_NOMIRRORHELP, WTNCA_NOSYSMENU,
        },
        Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW},
        WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongW, SW_HIDE, SW_SHOWNORMAL, SWP_FRAMECHANGED, SWP_NOACTIVATE,
            SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongW, SetWindowPos, WS_SYSMENU,
        },
    },
};
use wry::{WebContext, WebViewBuilder};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FALLBACK_EXIT_CODE: i32 = 42;
const RRF_SUBKEY_WOW6464KEY: u32 = 0x0001_0000;
const RRF_SUBKEY_WOW6432KEY: u32 = 0x0002_0000;
const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8D6B9E17-4A2B-4E12-A9C4-281F0B5F7A10}_is1";

#[derive(Debug)]
enum UserEvent {
    Drag,
    Minimize,
    Close(i32),
    PushScript(String),
    InstallFinished,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum IpcCommand {
    Init,
    Drag,
    Minimize,
    Close,
    FallbackClassic,
    Recheck,
    PickFolder { current: String },
    OpenUrl { url: String },
    StartInstall(InstallRequest),
    LaunchAndExit { exe_path: String, launch: bool },
}

#[derive(Debug, Deserialize)]
struct InstallRequest {
    install_dir: String,
    all_users: bool,
    assoc_torrent: bool,
    assoc_magnet: bool,
    desktop_icon: bool,
    install_vc: bool,
    install_wv2: bool,
    language: String,
}

#[derive(Debug, Serialize)]
struct SystemInfo {
    version: String,
    default_lang: String,
    os_64bit: bool,
    arch: String,
    wv2_ok: bool,
    wv2_version: String,
    vc_ok: bool,
    vc_version: String,
    user_dir: String,
    machine_dir: String,
    existing_dir: Option<String>,
    existing_all_users: bool,
    has_payload: bool,
}

#[derive(Debug, Serialize)]
struct ProgressEvent {
    percent: u8,
    stage: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
struct InstallDoneEvent {
    ok: bool,
    exe_path: String,
    error: String,
}

struct CliArgs {
    payload: Option<PathBuf>,
    version: String,
}

fn parse_args() -> CliArgs {
    let mut payload = None;
    let mut version = env!("CARGO_PKG_VERSION").to_string();
    let mut iter = std::env::args_os().skip(1);
    while let Some(arg) = iter.next() {
        let s = arg.to_string_lossy();
        if s == "--payload"
            && let Some(p) = iter.next()
        {
            payload = Some(PathBuf::from(p));
        } else if s == "--version"
            && let Some(v) = iter.next()
        {
            let v_str = v.to_string_lossy().trim().to_string();
            if !v_str.is_empty() {
                version = v_str;
            }
        }
    }
    CliArgs { payload, version }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn os_to_wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

fn detect_system_language() -> String {
    // SAFETY: GetUserDefaultUILanguage takes no pointers and always returns a valid LANGID.
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary = lang_id & 0x03ff;
    match primary {
        0x19 => "ru",
        0x0c => "fr",
        0x07 => "de",
        0x0a => "es",
        0x22 => "uk",
        _ => "en",
    }
    .to_string()
}

fn is_os_64bit() -> bool {
    cfg!(target_pointer_width = "64")
        || std::env::var_os("PROCESSOR_ARCHITEW6432").is_some()
        || std::env::var("PROCESSOR_ARCHITECTURE")
            .is_ok_and(|a| a.eq_ignore_ascii_case("AMD64") || a.eq_ignore_ascii_case("ARM64"))
}

fn reg_read_string(
    hive: windows_sys::Win32::System::Registry::HKEY,
    subkey: &str,
    value: &str,
    extra_flags: u32,
) -> Option<String> {
    let key_w = to_wide(subkey);
    let val_w = to_wide(value);
    let mut buf = vec![0u16; 2048];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: NUL-terminated UTF-16 strings and properly sized mutable buffer.
    let status = unsafe {
        RegGetValueW(
            hive,
            key_w.as_ptr(),
            val_w.as_ptr(),
            RRF_RT_REG_SZ | extra_flags,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if status != 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn reg_read_dword(
    hive: windows_sys::Win32::System::Registry::HKEY,
    subkey: &str,
    value: &str,
    extra_flags: u32,
) -> Option<u32> {
    let key_w = to_wide(subkey);
    let val_w = to_wide(value);
    let mut out: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    // SAFETY: NUL-terminated UTF-16 strings and 4-byte aligned output buffer.
    let status = unsafe {
        RegGetValueW(
            hive,
            key_w.as_ptr(),
            val_w.as_ptr(),
            RRF_RT_REG_DWORD | extra_flags,
            std::ptr::null_mut(),
            (&raw mut out).cast(),
            &mut len,
        )
    };
    (status == 0).then_some(out)
}

fn detect_webview2(os_64bit: bool) -> (bool, String) {
    const SUB_32: &str = r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const SUB_64: &str = r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let mut probes = vec![(HKEY_CURRENT_USER, SUB_32, 0u32)];
    if os_64bit {
        probes.push((HKEY_LOCAL_MACHINE, SUB_64, RRF_SUBKEY_WOW6464KEY));
        probes.push((HKEY_LOCAL_MACHINE, SUB_32, RRF_SUBKEY_WOW6464KEY));
        probes.push((HKEY_LOCAL_MACHINE, SUB_32, RRF_SUBKEY_WOW6432KEY));
    } else {
        probes.push((HKEY_LOCAL_MACHINE, SUB_32, 0));
    }
    for (hive, key, flags) in probes {
        if let Some(ver) = reg_read_string(hive, key, "pv", flags)
            && ver != "0.0.0.0"
        {
            return (true, ver);
        }
    }
    (false, String::new())
}

fn detect_vc_redist(os_64bit: bool) -> (bool, String) {
    if os_64bit {
        const VC_X64_KEY: &str = r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64";
        for flags in [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY] {
            if reg_read_dword(HKEY_LOCAL_MACHINE, VC_X64_KEY, "Installed", flags) == Some(1) {
                let ver = reg_read_string(HKEY_LOCAL_MACHINE, VC_X64_KEY, "Version", flags)
                    .unwrap_or_else(|| "14.x (x64)".into());
                return (true, ver);
            }
        }
        if let Some(root) = std::env::var_os("SystemRoot") {
            let sysnative = PathBuf::from(&root).join("Sysnative").join("vcruntime140.dll");
            let system32 = PathBuf::from(&root).join("System32").join("vcruntime140.dll");
            if sysnative.exists() || (cfg!(target_pointer_width = "64") && system32.exists()) {
                return (true, "14.x (x64)".into());
            }
        }
    } else {
        const VC_X86_KEY: &str = r"SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x86";
        if reg_read_dword(HKEY_LOCAL_MACHINE, VC_X86_KEY, "Installed", 0) == Some(1) {
            let ver = reg_read_string(HKEY_LOCAL_MACHINE, VC_X86_KEY, "Version", 0)
                .unwrap_or_else(|| "14.x (x86)".into());
            return (true, ver);
        }
        if let Some(root) = std::env::var_os("SystemRoot") {
            let dll = PathBuf::from(root).join("System32").join("vcruntime140.dll");
            if dll.exists() {
                return (true, "14.x (x86)".into());
            }
        }
    }
    (false, String::new())
}

fn detect_existing_install(os_64bit: bool) -> (Option<String>, bool) {
    if let Some(dir) = reg_read_string(HKEY_CURRENT_USER, UNINSTALL_KEY, "InstallLocation", 0) {
        return (Some(dir.trim_end_matches(['\\', '/']).to_string()), false);
    }
    let flags = if os_64bit { RRF_SUBKEY_WOW6464KEY } else { 0 };
    if let Some(dir) = reg_read_string(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, "InstallLocation", flags)
        .or_else(|| reg_read_string(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, "InstallLocation", 0))
    {
        return (Some(dir.trim_end_matches(['\\', '/']).to_string()), true);
    }
    (None, false)
}

fn default_dirs(os_64bit: bool) -> (String, String) {
    let user_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"))
        .join("Programs")
        .join("Aether")
        .to_string_lossy()
        .to_string();
    let machine_root = if os_64bit {
        std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles"))
    } else {
        std::env::var_os("ProgramFiles")
    };
    let machine_dir = machine_root
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        .join("Aether")
        .to_string_lossy()
        .to_string();
    (user_dir, machine_dir)
}

fn collect_system_info(args: &CliArgs) -> SystemInfo {
    let os_64bit = is_os_64bit();
    let (wv2_ok, wv2_version) = detect_webview2(os_64bit);
    let (vc_ok, vc_version) = detect_vc_redist(os_64bit);
    let (user_dir, machine_dir) = default_dirs(os_64bit);
    let (existing_dir, existing_all_users) = detect_existing_install(os_64bit);
    SystemInfo {
        version: args.version.clone(),
        default_lang: detect_system_language(),
        os_64bit,
        arch: if os_64bit {
            "Windows x64".into()
        } else {
            "Windows x86".into()
        },
        wv2_ok,
        wv2_version,
        vc_ok,
        vc_version,
        user_dir,
        machine_dir,
        existing_dir,
        existing_all_users,
        has_payload: args.payload.as_ref().is_some_and(|p| p.exists()),
    }
}

fn push_event(proxy: &EventLoopProxy<UserEvent>, fn_name: &str, payload_json: &str) {
    let script = format!("window.{fn_name} && window.{fn_name}({payload_json});");
    let _ = proxy.send_event(UserEvent::PushScript(script));
}

fn push_progress(proxy: &EventLoopProxy<UserEvent>, percent: u8, stage: &'static str, detail: impl Into<String>) {
    let ev = ProgressEvent {
        percent,
        stage,
        detail: detail.into(),
    };
    if let Ok(json) = serde_json::to_string(&ev) {
        push_event(proxy, "__onSetupProgress", &json);
    }
}

fn push_done(proxy: &EventLoopProxy<UserEvent>, ok: bool, exe_path: String, error: String) {
    let ev = InstallDoneEvent { ok, exe_path, error };
    if let Ok(json) = serde_json::to_string(&ev) {
        push_event(proxy, "__onSetupDone", &json);
    }
    let _ = proxy.send_event(UserEvent::InstallFinished);
}

fn shell_open(target: &str) {
    let open_w = to_wide("open");
    let target_w = to_wide(target);
    // SAFETY: NUL-terminated UTF-16 strings passed to ShellExecuteW.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            open_w.as_ptr(),
            target_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn run_elevated_and_wait(exe: &Path, params: &str) -> Result<u32, String> {
    let verb_w = to_wide("runas");
    let file_w = os_to_wide(exe.as_os_str());
    let params_w = to_wide(params);
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = verb_w.as_ptr();
    sei.lpFile = file_w.as_ptr();
    sei.lpParameters = params_w.as_ptr();
    sei.nShow = SW_HIDE;

    // SAFETY: `sei` is properly initialized and all wide strings remain valid across the call.
    let ok = unsafe { ShellExecuteExW(&raw mut sei) };
    if ok == 0 {
        return Err("Administrator elevation was cancelled or failed".into());
    }
    if sei.hProcess.is_null() {
        return Ok(0);
    }
    let mut exit_code: u32 = 1;
    // SAFETY: `sei.hProcess` is a valid process handle returned by ShellExecuteExW.
    unsafe {
        WaitForSingleObject(sei.hProcess, INFINITE);
        let _ = GetExitCodeProcess(sei.hProcess, &raw mut exit_code);
        CloseHandle(sei.hProcess);
    }
    Ok(exit_code)
}

fn download_with_curl(url: &str, dest: &Path) -> Result<(), String> {
    let status = Command::new("curl.exe")
        .args(["-fsSL", "--retry", "2", "--connect-timeout", "15", "-o"])
        .arg(dest)
        .arg(url)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Failed to invoke curl.exe: {e}"))?;
    if !status.success() {
        return Err(format!("Download failed (curl exit code {:?})", status.code()));
    }
    Ok(())
}

fn quote_inno_arg(flag: &str, val: &str) -> String {
    let escaped = val.replace('"', "\"\"");
    format!("{flag}=\"{escaped}\"")
}

fn is_aether_running() -> bool {
    let Ok(out) = Command::new("tasklist.exe")
        .args(["/FI", "IMAGENAME eq aether-torrent.exe", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    text.to_ascii_lowercase().contains("aether-torrent.exe")
}

fn close_running_aether() {
    if !is_aether_running() {
        return;
    }
    if let Some(dirs) = ProjectDirs::from("io", "aether", "AetherTorrent") {
        let port_file = dirs.data_local_dir().join("instance.port");
        if let Ok(raw) = std::fs::read_to_string(port_file)
            && let Ok(port) = raw.trim().parse::<u16>()
        {
            let _ = Command::new("curl.exe")
                .args([
                    "-fsS",
                    "-X",
                    "POST",
                    "--max-time",
                    "2",
                    &format!("http://127.0.0.1:{port}/api/app/quit"),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    }
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(350));
        if !is_aether_running() {
            return;
        }
    }
    let _ = Command::new("taskkill.exe")
        .args(["/F", "/IM", "aether-torrent.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    std::thread::sleep(Duration::from_millis(500));
}

fn read_inno_log_tail(log_path: &Path) -> Option<String> {
    let bytes = std::fs::read(log_path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let best = lines
        .iter()
        .rev()
        .find(|l| {
            let low = l.to_ascii_lowercase();
            low.contains("error")
                || low.contains("failed")
                || low.contains("exception")
                || low.contains("cannot")
                || low.contains("unable")
        })
        .or_else(|| lines.last())?;
    let trimmed: String = best.chars().take(220).collect();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn seed_initial_language(lang: &str) {
    if !matches!(lang, "en" | "ru" | "fr") {
        return;
    }
    let Some(dirs) = ProjectDirs::from("io", "aether", "AetherTorrent") else {
        return;
    };
    let cfg_path = dirs.config_dir().join("config.json");
    if cfg_path.exists() {
        return;
    }
    if let Some(parent) = cfg_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(cfg_path, format!("{{\n  \"language\": \"{lang}\"\n}}\n"));
}

fn execute_install(payload: Option<PathBuf>, req: InstallRequest, proxy: EventLoopProxy<UserEvent>) {
    let Some(payload_path) = payload.filter(|p| p.exists()) else {
        push_done(
            &proxy,
            false,
            String::new(),
            "Installer payload was not found. Please re-download Aether Setup.".into(),
        );
        return;
    };

    let tmp_dir = std::env::temp_dir().join(format!("aether-rt-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);

    if req.install_vc {
        let os_64 = is_os_64bit();
        let (vc_url, vc_file, vc_label) = if os_64 {
            (
                "https://aka.ms/vs/17/release/vc_redist.x64.exe",
                "vc_redist.x64.exe",
                "Visual C++ 2015-2022 (x64)",
            )
        } else {
            (
                "https://aka.ms/vs/17/release/vc_redist.x86.exe",
                "vc_redist.x86.exe",
                "Visual C++ 2015-2022 (x86)",
            )
        };
        push_progress(&proxy, 12, "dl_vc", vc_label);
        let vc_exe = tmp_dir.join(vc_file);
        if let Err(err) = download_with_curl(vc_url, &vc_exe) {
            push_done(&proxy, false, String::new(), err);
            return;
        }
        push_progress(&proxy, 26, "inst_vc", vc_label);
        let res = Command::new(&vc_exe)
            .args(["/install", "/passive", "/norestart"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::fs::remove_file(&vc_exe);
        if let Err(err) = res {
            push_done(&proxy, false, String::new(), format!("Visual C++ setup failed: {err}"));
            return;
        }
    }

    if req.install_wv2 {
        push_progress(&proxy, 38, "dl_wv2", "Microsoft Edge WebView2 Runtime");
        let wv2_exe = tmp_dir.join("MicrosoftEdgeWebview2Setup.exe");
        if let Err(err) = download_with_curl("https://go.microsoft.com/fwlink/p/?LinkId=2124703", &wv2_exe) {
            push_done(&proxy, false, String::new(), err);
            return;
        }
        push_progress(&proxy, 48, "inst_wv2", "Microsoft Edge WebView2 Runtime");
        let res = Command::new(&wv2_exe)
            .args(["/silent", "/install"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::fs::remove_file(&wv2_exe);
        if let Err(err) = res {
            push_done(&proxy, false, String::new(), format!("WebView2 setup failed: {err}"));
            return;
        }
    }

    let _ = std::fs::remove_dir(&tmp_dir);

    push_progress(&proxy, 52, "closing_app", String::new());
    close_running_aether();

    push_progress(&proxy, 56, "extracting", req.install_dir.clone());

    let mut tasks = Vec::new();
    if req.assoc_torrent {
        tasks.push("assoc_torrent");
    }
    if req.assoc_magnet {
        tasks.push("assoc_magnet");
    }
    if req.desktop_icon {
        tasks.push("desktopicon");
    }
    let tasks_str = tasks.join(",");

    let lang_inno = match req.language.as_str() {
        "ru" => "russian",
        "fr" => "french",
        "de" => "german",
        "es" => "spanish",
        "uk" => "ukrainian",
        _ => "english",
    };

    let scope_arg = if req.all_users { "/ALLUSERS" } else { "/CURRENTUSER" };
    let clean_dir = req.install_dir.trim().trim_matches('"');
    let log_path = std::env::temp_dir().join(format!("aether-inno-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&log_path);
    let lang_arg = format!("/LANG={lang_inno}");

    let pulse_stop = Arc::new(AtomicBool::new(false));
    let pulse_flag = Arc::clone(&pulse_stop);
    let pulse_proxy = proxy.clone();
    let pulse_handle = std::thread::spawn(move || {
        let mut p: u8 = 58;
        while !pulse_flag.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(240));
            if pulse_flag.load(Ordering::Relaxed) {
                break;
            }
            if p < 91 {
                p += 3;
                push_progress(&pulse_proxy, p, "configuring", String::new());
            }
        }
    });

    let install_result: Result<(), String> = if req.all_users {
        let dir_arg = quote_inno_arg("/DIR", clean_dir);
        let tasks_arg = quote_inno_arg("/TASKS", &tasks_str);
        let log_arg = quote_inno_arg("/LOG", &log_path.to_string_lossy());
        let param_line = format!(
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- {scope_arg} {lang_arg} {dir_arg} {tasks_arg} {log_arg}"
        );
        match run_elevated_and_wait(&payload_path, &param_line) {
            Ok(0) => Ok(()),
            Ok(code) => {
                let detail = read_inno_log_tail(&log_path)
                    .map(|d| format!(": {d}"))
                    .unwrap_or_default();
                Err(format!("Setup exited with code {code}{detail}"))
            }
            Err(e) => Err(e),
        }
    } else {
        // Command::arg escapes embedded quotes, so pass unquoted /FLAG=value args directly.
        let dir_arg = format!("/DIR={clean_dir}");
        let tasks_arg = format!("/TASKS={tasks_str}");
        let log_arg = format!("/LOG={}", log_path.display());
        let mut cmd = Command::new(&payload_path);
        cmd.args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/SP-",
            scope_arg,
            &lang_arg,
            &dir_arg,
            &tasks_arg,
            &log_arg,
        ])
        .creation_flags(CREATE_NO_WINDOW);
        match cmd.status() {
            Ok(st) if st.success() => Ok(()),
            Ok(st) => {
                let code = st.code().unwrap_or(1);
                let detail = read_inno_log_tail(&log_path)
                    .map(|d| format!(": {d}"))
                    .unwrap_or_default();
                Err(format!("Setup exited with code {code}{detail}"))
            }
            Err(e) => Err(format!("Failed to launch setup payload: {e}")),
        }
    };
    let _ = std::fs::remove_file(&log_path);

    pulse_stop.store(true, Ordering::Relaxed);
    let _ = pulse_handle.join();

    if let Err(err) = install_result {
        push_done(&proxy, false, String::new(), err);
        return;
    }

    let exe_path = PathBuf::from(req.install_dir.trim()).join("aether-torrent.exe");
    if !exe_path.exists() {
        push_done(
            &proxy,
            false,
            String::new(),
            "Installation finished, but aether-torrent.exe was not found in the target folder.".into(),
        );
        return;
    }

    seed_initial_language(&req.language);
    push_progress(&proxy, 100, "complete", String::new());
    push_done(&proxy, true, exe_path.to_string_lossy().to_string(), String::new());
}

fn build_app_icon() -> Option<Icon> {
    // Simple 32x32 procedural orbital icon matching Aether.
    let s = 32usize;
    let mut rgba = vec![0u8; s * s * 4];
    for y in 0..s {
        for x in 0..s {
            let fx = x as f32 / (s - 1) as f32 - 0.5;
            let fy = y as f32 / (s - 1) as f32 - 0.5;
            let dist = (fx * fx + fy * fy).sqrt();
            let idx = (y * s + x) * 4;
            if dist <= 0.46 {
                let t = ((fx + 0.5) * 0.6 + (fy + 0.5) * 0.4).clamp(0.0, 1.0);
                rgba[idx] = (14.0 + t * 24.0) as u8;
                rgba[idx + 1] = (20.0 + t * 14.0) as u8;
                rgba[idx + 2] = (50.0 + t * 38.0) as u8;
                rgba[idx + 3] = 255;
                if dist <= 0.14 {
                    rgba[idx] = 80;
                    rgba[idx + 1] = 221;
                    rgba[idx + 2] = 241;
                } else {
                    let rx = fx * 0.86 + fy * 0.5;
                    let ry = -fx * 0.5 + fy * 0.86;
                    let ring = ((rx / 0.36).powi(2) + (ry / 0.15).powi(2)).sqrt();
                    if (ring - 1.0).abs() < 0.14 {
                        rgba[idx] = 56;
                        rgba[idx + 1] = 189;
                        rgba[idx + 2] = 248;
                    }
                }
            }
        }
    }
    Icon::from_rgba(rgba, s as u32, s as u32).ok()
}

fn win32_hwnd(window: &Window) -> Option<HWND> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as HWND),
        _ => None,
    }
}

fn apply_glass_chrome(window: &Window) {
    if let Some(hwnd) = win32_hwnd(window) {
        let mask = WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON | WTNCA_NOSYSMENU | WTNCA_NOMIRRORHELP;
        let opts = WTA_OPTIONS {
            dwFlags: mask,
            dwMask: mask,
        };
        // SAFETY: `hwnd` is a valid top-level Win32 window and `opts` is valid on the stack.
        unsafe {
            let _ = SetWindowThemeAttribute(
                hwnd,
                WTA_NONCLIENT,
                (&raw const opts).cast(),
                std::mem::size_of::<WTA_OPTIONS>() as u32,
            );
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if (style & WS_SYSMENU) != 0 {
                SetWindowLongW(hwnd, GWL_STYLE, (style & !WS_SYSMENU) as i32);
                let _ = SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
            const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
            const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
            const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
            let dark: i32 = 1;
            let round: i32 = 2;
            let backdrop: i32 = 3;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
            if window_vibrancy::apply_mica(window, Some(true)).is_ok() {
                let _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&raw const backdrop).cast(), 4);
            } else if window_vibrancy::apply_acrylic(window, Some((10, 14, 28, 228))).is_err() {
                window.set_background_color(Some((10, 14, 28, 255)));
            }
        }
    }
}

fn main() {
    let args = parse_args();
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = match WindowBuilder::new()
        .with_title("Aether Setup")
        .with_inner_size(LogicalSize::new(880.0, 560.0))
        .with_resizable(false)
        .with_maximizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_window_icon(build_app_icon())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(_) => std::process::exit(FALLBACK_EXIT_CODE),
    };

    if let Some(monitor) = window.current_monitor().or_else(|| window.primary_monitor()) {
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let w_size = window.outer_size();
        let x = m_pos.x + (m_size.width as i32 - w_size.width as i32) / 2;
        let y = m_pos.y + (m_size.height as i32 - w_size.height as i32) / 2;
        window.set_outer_position(tao::dpi::PhysicalPosition::new(x.max(0), y.max(0)));
    }

    apply_glass_chrome(&window);

    let installing = Arc::new(AtomicBool::new(false));
    let ipc_installing = Arc::clone(&installing);
    let ipc_proxy = proxy.clone();
    let payload_for_ipc = args.payload.clone();
    let sys_info_args = CliArgs {
        payload: args.payload.clone(),
        version: args.version.clone(),
    };

    let wv2_data_dir = std::env::temp_dir().join("AetherSetupWebView2");
    let _ = std::fs::create_dir_all(&wv2_data_dir);
    let mut web_context = WebContext::new(Some(wv2_data_dir));

    let webview = match WebViewBuilder::new_with_web_context(&mut web_context)
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_html(include_str!("../ui/index.html"))
        .with_ipc_handler(move |req| {
            let Ok(cmd) = serde_json::from_str::<IpcCommand>(req.body()) else {
                return;
            };
            match cmd {
                IpcCommand::Init => {
                    if let Ok(json) = serde_json::to_string(&collect_system_info(&sys_info_args)) {
                        push_event(&ipc_proxy, "__onSetupInit", &json);
                    }
                }
                IpcCommand::Drag => {
                    let _ = ipc_proxy.send_event(UserEvent::Drag);
                }
                IpcCommand::Minimize => {
                    let _ = ipc_proxy.send_event(UserEvent::Minimize);
                }
                IpcCommand::Close => {
                    if !ipc_installing.load(Ordering::Relaxed) {
                        let _ = ipc_proxy.send_event(UserEvent::Close(0));
                    }
                }
                IpcCommand::FallbackClassic => {
                    let _ = ipc_proxy.send_event(UserEvent::Close(FALLBACK_EXIT_CODE));
                }
                IpcCommand::Recheck => {
                    if let Ok(json) = serde_json::to_string(&collect_system_info(&sys_info_args)) {
                        push_event(&ipc_proxy, "__onSetupRecheck", &json);
                    }
                }
                IpcCommand::PickFolder { current } => {
                    let proxy = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        let mut dlg = rfd::FileDialog::new();
                        let cur_path = PathBuf::from(&current);
                        if cur_path.exists() {
                            dlg = dlg.set_directory(&cur_path);
                        } else if let Some(parent) = cur_path.parent().filter(|p| p.exists()) {
                            dlg = dlg.set_directory(parent);
                        }
                        if let Some(picked) = dlg.pick_folder() {
                            let final_path = if picked
                                .file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| n.eq_ignore_ascii_case("Aether"))
                            {
                                picked
                            } else {
                                picked.join("Aether")
                            };
                            if let Ok(json) = serde_json::to_string(&final_path.to_string_lossy().to_string()) {
                                push_event(&proxy, "__onFolderPicked", &json);
                            }
                        }
                    });
                }
                IpcCommand::OpenUrl { url } => {
                    if url.starts_with("https://") {
                        shell_open(&url);
                    }
                }
                IpcCommand::StartInstall(install_req) => {
                    if ipc_installing
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_err()
                    {
                        return;
                    }
                    let payload = payload_for_ipc.clone();
                    let proxy = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        execute_install(payload, install_req, proxy);
                    });
                }
                IpcCommand::LaunchAndExit { exe_path, launch } => {
                    if launch && !exe_path.is_empty() && Path::new(&exe_path).exists() {
                        shell_open(&exe_path);
                    }
                    let _ = ipc_proxy.send_event(UserEvent::Close(0));
                }
            }
        })
        .build(&window)
    {
        Ok(wv) => wv,
        Err(_) => std::process::exit(FALLBACK_EXIT_CODE),
    };

    let mut exit_code = 0;
    event_loop.run_return(|event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !installing.load(Ordering::Relaxed) {
                    exit_code = 0;
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::Drag => {
                    let _ = window.drag_window();
                }
                UserEvent::Minimize => {
                    window.set_minimized(true);
                }
                UserEvent::Close(code) => {
                    exit_code = code;
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::PushScript(script) => {
                    let _ = webview.evaluate_script(&script);
                }
                UserEvent::InstallFinished => {
                    installing.store(false, Ordering::Release);
                }
            },
            _ => {}
        }
    });

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
