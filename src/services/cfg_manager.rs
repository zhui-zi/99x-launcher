use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::UNIX_EPOCH;

use regex::Regex;

use crate::models::CfgFileInfo;

static VCFG_BINDINGS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)"bindings"\s*\{"#).unwrap());
static VCFG_PAIR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"]+)"\s+"([^"]*)""#).unwrap());

pub fn get_cfg_dir(cs2_path: &str) -> PathBuf {
    if cs2_path.trim().is_empty() {
        return PathBuf::new();
    }
    Path::new(cs2_path).join("game").join("csgo").join("cfg")
}

pub fn list_cfg_files(cs2_path: &str) -> (String, Vec<CfgFileInfo>) {
    let cfg_dir = get_cfg_dir(cs2_path);
    let dir_str = cfg_dir.to_string_lossy().into_owned();
    if cfg_dir.as_os_str().is_empty() || !cfg_dir.exists() {
        return (dir_str, Vec::new());
    }

    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&cfg_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !name.to_lowercase().ends_with(".cfg") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let mtime_ms = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                files.push(CfgFileInfo {
                    name: name.to_string(),
                    file_path: path.to_string_lossy().into_owned(),
                    size_bytes: meta.len(),
                    mtime_ms,
                });
            }
        }
    }

    files.sort_by(|a, b| {
        let a_auto = a.name.eq_ignore_ascii_case("autoexec.cfg");
        let b_auto = b.name.eq_ignore_ascii_case("autoexec.cfg");
        match (a_auto, b_auto) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        }
    });

    (dir_str, files)
}

pub fn read_cfg_file(cs2_path: &str, file_name: &str) -> (bool, String, String) {
    let cfg_dir = get_cfg_dir(cs2_path);
    if cfg_dir.as_os_str().is_empty() {
        return (false, String::new(), String::new());
    }
    let safe = Path::new(if file_name.is_empty() {
        "autoexec.cfg"
    } else {
        file_name
    })
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("autoexec.cfg");
    let target = cfg_dir.join(safe);
    let target_str = target.to_string_lossy().into_owned();
    if !target.exists() {
        return (false, target_str, String::new());
    }
    match std::fs::read_to_string(&target) {
        Ok(content) => (true, target_str, content),
        Err(_) => (false, target_str, String::new()),
    }
}

pub fn write_cfg_file(cs2_path: &str, file_name: &str, content: &str) -> Result<String, String> {
    let cfg_dir = get_cfg_dir(cs2_path);
    if cfg_dir.as_os_str().is_empty() || !cfg_dir.exists() {
        return Err("未找到 CS2 cfg 目录，请先在设置中配置正确的 CS2 安装路径".to_string());
    }
    let safe = Path::new(if file_name.is_empty() {
        "autoexec.cfg"
    } else {
        file_name
    })
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("autoexec.cfg");

    let final_name = if safe.to_lowercase().ends_with(".cfg") {
        safe.to_string()
    } else {
        format!("{safe}.cfg")
    };
    let target = cfg_dir.join(final_name);

    // Preserve first-time .bak backup
    if target.exists() {
        let mut bak = target.as_os_str().to_os_string();
        bak.push(".bak");
        let bak_path = PathBuf::from(bak);
        if !bak_path.exists() {
            let _ = std::fs::copy(&target, &bak_path);
        }
    }

    std::fs::write(&target, content).map_err(|e| format!("写入 CFG 文件失败: {e}"))?;
    Ok(target.to_string_lossy().into_owned())
}

#[allow(dead_code)]
pub fn delete_cfg_file(cs2_path: &str, file_name: &str) -> Result<(), String> {
    let cfg_dir = get_cfg_dir(cs2_path);
    if cfg_dir.as_os_str().is_empty() || !cfg_dir.exists() {
        return Err("未找到 CS2 cfg 目录".to_string());
    }
    let safe = Path::new(file_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if safe.is_empty() || safe.eq_ignore_ascii_case("autoexec.cfg") {
        return Err("autoexec.cfg 不支持直接删除，请清空内容或单独移除模块".to_string());
    }
    let target = cfg_dir.join(safe);
    if target.exists() {
        std::fs::remove_file(&target).map_err(|e| format!("删除 CFG 文件失败: {e}"))?;
    }
    Ok(())
}

fn parse_vcfg_bindings(text: &str) -> HashMap<String, String> {
    let mut result = HashMap::new();
    let Some(m) = VCFG_BINDINGS_RE.find(text) else {
        return result;
    };
    let open_brace = m.end() - 1;
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut close_brace = None;
    for (i, &b) in bytes.iter().enumerate().skip(open_brace) {
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                close_brace = Some(i);
                break;
            }
        }
    }
    let Some(end) = close_brace else {
        return result;
    };
    let block = &text[open_brace + 1..end];
    for caps in VCFG_PAIR_RE.captures_iter(block) {
        let key = caps
            .get(1)
            .map(|x| x.as_str().trim().to_lowercase())
            .unwrap_or_default();
        let cmd = caps
            .get(2)
            .map(|x| x.as_str().trim().to_string())
            .unwrap_or_default();
        if !key.is_empty() {
            result.insert(key, cmd);
        }
    }
    result
}

pub fn read_cs2_user_keys(steam_path: &str) -> (bool, String, HashMap<String, String>) {
    if steam_path.trim().is_empty() {
        return (false, String::new(), HashMap::new());
    }
    let userdata_dir = Path::new(steam_path).join("userdata");
    if !userdata_dir.exists() {
        return (false, String::new(), HashMap::new());
    }

    let mut latest_file: Option<PathBuf> = None;
    let mut latest_mtime = 0u128;

    if let Ok(accounts) = std::fs::read_dir(&userdata_dir) {
        for acc in accounts.flatten() {
            let path = acc.path();
            if !path.is_dir() {
                continue;
            }
            if acc.file_name() == "0" {
                continue;
            }
            let candidate = path
                .join("730")
                .join("local")
                .join("cfg")
                .join("cs2_user_keys_0_slot0.vcfg");
            if !candidate.exists() {
                continue;
            }
            if let Ok(meta) = std::fs::metadata(&candidate) {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                if mtime >= latest_mtime {
                    latest_mtime = mtime;
                    latest_file = Some(candidate);
                }
            }
        }
    }

    let Some(file) = latest_file else {
        return (false, String::new(), HashMap::new());
    };
    let Ok(raw) = std::fs::read_to_string(&file) else {
        return (false, String::new(), HashMap::new());
    };
    (
        true,
        file.to_string_lossy().into_owned(),
        parse_vcfg_bindings(&raw),
    )
}
