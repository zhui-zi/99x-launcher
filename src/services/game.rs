use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::models::{LaunchMode, RegionFlag, ServerCommunity};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Default)]
pub struct DetectedPaths {
    pub cs2_path: String,
    pub steam_path: String,
}

#[cfg(windows)]
fn read_steam_path_from_registry() -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, REG_SZ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let subkey: Vec<u16> = "Software\\Valve\\Steam\0".encode_utf16().collect();
    let value_name: Vec<u16> = "SteamPath\0".encode_utf16().collect();

    unsafe {
        let mut hkey = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut reg_type: u32 = 0;
        let mut size: u32 = 0;
        let query_len = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut reg_type,
            std::ptr::null_mut(),
            &mut size,
        );
        if query_len != 0 || reg_type != REG_SZ || size == 0 {
            RegCloseKey(hkey);
            return None;
        }
        let mut buf: Vec<u16> = vec![0u16; (size as usize / 2) + 1];
        let status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if status != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let raw = String::from_utf16_lossy(&buf[..len]);
        Some(raw.trim().replace('/', "\\"))
    }
}

#[cfg(not(windows))]
fn read_steam_path_from_registry() -> Option<String> {
    None
}

pub fn detect_game_paths() -> DetectedPaths {
    let mut cs2_path = String::new();
    let mut steam_path = String::new();

    // 1. Check EXG assistant config if present
    let exg_cfg = Path::new(r"C:\Users\keita\OneDrive\Game\CSGO\exg小助手\exg_assistant.json");
    if exg_cfg.exists() {
        if let Ok(raw) = std::fs::read_to_string(exg_cfg) {
            if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
                if let Some(p) = parsed.get("lastCs2Path").and_then(Value::as_str) {
                    if Path::new(p).exists() {
                        cs2_path = p.to_string();
                    }
                }
            }
        }
    }

    // 2. Read SteamPath from Windows Registry
    if let Some(sp) = read_steam_path_from_registry() {
        steam_path = sp;
    }

    // 3. Probe common CS2 install locations
    if cs2_path.is_empty() {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if !steam_path.is_empty() {
            candidates.push(
                Path::new(&steam_path)
                    .join("steamapps")
                    .join("common")
                    .join("Counter-Strike Global Offensive"),
            );
        }
        for fixed in [
            r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive",
            r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive",
            r"E:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive",
            r"D:\Steam\steamapps\common\Counter-Strike Global Offensive",
        ] {
            candidates.push(PathBuf::from(fixed));
        }
        for dir in candidates {
            if dir.join("game").join("bin").join("win64").join("cs2.exe").exists() || dir.exists() {
                cs2_path = dir.to_string_lossy().into_owned();
                break;
            }
        }
    }

    DetectedPaths {
        cs2_path,
        steam_path,
    }
}

pub fn is_cs2_running() -> bool {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("tasklist");
        cmd.args(["/FI", "IMAGENAME eq cs2.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW);
        if let Ok(out) = cmd.output() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            return stdout.to_lowercase().contains("cs2.exe");
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn percent_encode_args(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'+'
            | b':' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// Resolve the effective Steam launch protocol for a given community.
/// ZED's CS2 nodes often trigger Steam's "invalid app id specified by server" error on
/// `steam://connect/` when Steam's legacy GameInfoDialog A2S probe fails; ZED's official portal
/// uses `steam://rungameid/730//+connect%20...` to specify AppID 730 explicitly.
pub fn effective_launch_mode(configured: LaunchMode, community: ServerCommunity) -> LaunchMode {
    match community {
        ServerCommunity::Zed => LaunchMode::SteamRungameid,
        _ => configured,
    }
}

pub fn build_connect_url(
    ip: &str,
    port: u16,
    launch_mode: LaunchMode,
    region_flag: RegionFlag,
    extra_launch_args: &str,
    cs2_running: bool,
) -> String {
    let addr = format!("{ip}:{port}");
    match launch_mode {
        LaunchMode::SteamConnect => format!("steam://connect/{addr}"),
        LaunchMode::SteamRungameid => {
            let mut args: Vec<String> = Vec::new();
            if !cs2_running {
                match region_flag {
                    RegionFlag::Worldwide => args.push("-worldwide".to_string()),
                    RegionFlag::Perfectworld => args.push("-perfectworld".to_string()),
                    RegionFlag::None => {}
                }
                let extra = extra_launch_args.trim();
                if !extra.is_empty() {
                    args.push(extra.to_string());
                }
            }
            args.push(format!("+connect {addr}"));
            format!(
                "steam://rungameid/730//{}",
                percent_encode_args(&args.join(" "))
            )
        }
    }
}

pub fn connect_to_server(
    ip: &str,
    port: u16,
    launch_mode: LaunchMode,
    region_flag: RegionFlag,
    extra_launch_args: &str,
) -> Result<String, String> {
    let cs2_running = if launch_mode == LaunchMode::SteamRungameid {
        is_cs2_running()
    } else {
        false
    };
    let url = build_connect_url(
        ip,
        port,
        launch_mode,
        region_flag,
        extra_launch_args,
        cs2_running,
    );

    open::that(&url)
        .map(|_| url)
        .map_err(|e| format!("启动 Steam 失败: {e}"))
}
