#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    ffi::OsString,
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};

const SETUP_UI_DEFLATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/setup_ui.deflate"));
const WV2_LOADER_DEFLATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/wv2loader.deflate"));
const INNER_SETUP_EXE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/inner_setup.exe"));
const FALLBACK_EXIT_CODE: i32 = 42;
const RRF_SUBKEY_WOW6464KEY: u32 = 0x0001_0000;
const RRF_SUBKEY_WOW6432KEY: u32 = 0x0002_0000;

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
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
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: NUL-terminated UTF-16 strings and properly sized buffer.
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

fn has_webview2_runtime() -> bool {
    const SUB_32: &str =
        r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const SUB_64: &str =
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let mut probes = vec![(HKEY_CURRENT_USER, SUB_32, 0u32)];
    if is_os_64bit() {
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
            return true;
        }
    }
    false
}

fn is_silent_or_update_arg(arg: &std::ffi::OsStr) -> bool {
    let lower = arg.to_string_lossy().to_ascii_lowercase();
    lower == "/silent"
        || lower == "/verysilent"
        || lower == "/sp-"
        || lower.starts_with("/aetherupdatepid=")
}

fn run_inner_setup(inner_path: &PathBuf, args: &[OsString]) -> i32 {
    match Command::new(inner_path).args(args).status() {
        Ok(status) => status.code().unwrap_or(0),
        Err(_) => 1,
    }
}

fn run() -> i32 {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!("AetherSetup-{}-{stamp}", std::process::id()));
    if fs::create_dir_all(&temp_dir).is_err() {
        return 1;
    }
    let _guard = TempDirGuard(temp_dir.clone());

    let inner_path = temp_dir.join("aether-inner-setup.exe");
    if fs::write(&inner_path, INNER_SETUP_EXE).is_err() {
        return 1;
    }

    if args.iter().any(|a| is_silent_or_update_arg(a)) || !has_webview2_runtime() {
        return run_inner_setup(&inner_path, &args);
    }

    let Ok(ui_bytes) = miniz_oxide::inflate::decompress_to_vec(SETUP_UI_DEFLATE) else {
        return run_inner_setup(&inner_path, &args);
    };
    let Ok(loader_bytes) = miniz_oxide::inflate::decompress_to_vec(WV2_LOADER_DEFLATE) else {
        return run_inner_setup(&inner_path, &args);
    };

    let ui_path = temp_dir.join("aether-setup-ui.exe");
    let loader_path = temp_dir.join("WebView2Loader.dll");
    if fs::write(&ui_path, ui_bytes).is_err() || fs::write(&loader_path, loader_bytes).is_err() {
        return run_inner_setup(&inner_path, &args);
    }

    match Command::new(&ui_path)
        .arg("--payload")
        .arg(&inner_path)
        .arg("--version")
        .arg(env!("CARGO_PKG_VERSION"))
        .status()
    {
        Ok(status) => {
            let code = status.code().unwrap_or(1);
            if code == FALLBACK_EXIT_CODE {
                run_inner_setup(&inner_path, &args)
            } else {
                code
            }
        }
        Err(_) => run_inner_setup(&inner_path, &args),
    }
}

fn main() {
    let code = run();
    if code != 0 {
        std::process::exit(code);
    }
}
