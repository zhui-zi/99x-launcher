use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use regex::Regex;
use reqwest::Client;
use serde_json::Value;

use crate::models::{MapFileEntry, MapScanResult};

static WORKSHOP_TITLE_CACHE: LazyLock<Mutex<HashMap<String, String>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

static COMMUNITY_PREFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(ze_|zm_|mg_|surf_|kz_|bhop_|rp_|ttt_|jb_|ba_|ph_|dr_|aim_|awp_)").unwrap()
});

fn dir_stats(dir_path: &Path) -> (u64, u32, i64, String) {
    let mut size_bytes = 0u64;
    let mut file_count = 0u32;
    let mut latest_mtime = 0i64;
    let mut first_vpk = String::new();

    fn walk(
        p: &Path,
        size_bytes: &mut u64,
        file_count: &mut u32,
        latest_mtime: &mut i64,
        first_vpk: &mut String,
    ) {
        let Ok(entries) = std::fs::read_dir(p) else {
            return;
        };
        for entry in entries.flatten() {
            let full = entry.path();
            if full.is_dir() {
                walk(&full, size_bytes, file_count, latest_mtime, first_vpk);
            } else if let Ok(meta) = entry.metadata() {
                *size_bytes += meta.len();
                *file_count += 1;
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);
                if mtime > *latest_mtime {
                    *latest_mtime = mtime;
                }
                if first_vpk.is_empty() {
                    if let Some(fname) = full.file_name().and_then(|n| n.to_str()) {
                        let lower = fname.to_lowercase();
                        if lower.ends_with(".vpk") || lower.ends_with(".bsp") {
                            let stripped = fname
                                .strip_suffix("_dir.vpk")
                                .or_else(|| fname.strip_suffix(".vpk"))
                                .or_else(|| fname.strip_suffix(".bsp"))
                                .unwrap_or(fname);
                            *first_vpk = stripped.to_string();
                        }
                    }
                }
            }
        }
    }

    walk(
        dir_path,
        &mut size_bytes,
        &mut file_count,
        &mut latest_mtime,
        &mut first_vpk,
    );
    (size_bytes, file_count, latest_mtime, first_vpk)
}

fn resolve_workshop_dir(cs2_path: &str) -> PathBuf {
    if cs2_path.trim().is_empty() {
        return PathBuf::new();
    }
    let candidate = Path::new(cs2_path)
        .join("..")
        .join("..")
        .join("workshop")
        .join("content")
        .join("730");
    if candidate.exists() {
        std::fs::canonicalize(&candidate).unwrap_or(candidate)
    } else {
        PathBuf::new()
    }
}

async fn fetch_workshop_titles_batch(client: &Client, ids: &[String]) {
    let missing: Vec<String> = {
        let cache = WORKSHOP_TITLE_CACHE.lock().unwrap();
        ids.iter()
            .filter(|id| id.chars().all(|c| c.is_ascii_digit()) && !cache.contains_key(*id))
            .cloned()
            .collect()
    };

    if missing.is_empty() {
        return;
    }

    for chunk in missing.chunks(50) {
        let mut form: Vec<(String, String)> = Vec::with_capacity(chunk.len() + 1);
        form.push(("itemcount".to_string(), chunk.len().to_string()));
        for (idx, id) in chunk.iter().enumerate() {
            form.push((format!("publishedfileids[{idx}]"), id.clone()));
        }
        let resp = client
            .post("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/")
            .form(&form)
            .timeout(Duration::from_secs(7))
            .send()
            .await;

        if let Ok(r) = resp {
            if r.status().is_success() {
                if let Ok(json) = r.json::<Value>().await {
                    if let Some(details) = json
                        .get("response")
                        .and_then(|x| x.get("publishedfiledetails"))
                        .and_then(Value::as_array)
                    {
                        let mut cache = WORKSHOP_TITLE_CACHE.lock().unwrap();
                        for d in details {
                            if let (Some(fid), Some(title)) = (
                                d.get("publishedfileid").and_then(Value::as_str),
                                d.get("title").and_then(Value::as_str),
                            ) {
                                let t = title.trim();
                                if !t.is_empty() {
                                    cache.insert(fid.to_string(), t.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub async fn scan_cs2_map_files(client: &Client, cs2_path: &str) -> MapScanResult {
    let cs2_owned = cs2_path.to_string();
    let (workshop_dir, local_maps_dir, mut entries, ids_to_resolve) =
        tokio::task::spawn_blocking(move || scan_disk_sync(&cs2_owned))
            .await
            .unwrap_or_default();

    if !ids_to_resolve.is_empty() {
        fetch_workshop_titles_batch(client, &ids_to_resolve).await;
        let cache = WORKSHOP_TITLE_CACHE.lock().unwrap();
        for e in &mut entries {
            if let Some(wid) = &e.workshop_id {
                if let Some(title) = cache.get(wid) {
                    e.name = title.clone();
                }
            }
        }
    }

    entries.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    let total_size_bytes = entries.iter().map(|e| e.size_bytes).sum();

    MapScanResult {
        workshop_dir,
        local_maps_dir,
        total_size_bytes,
        entries,
    }
}

fn scan_disk_sync(cs2_path: &str) -> (String, String, Vec<MapFileEntry>, Vec<String>) {
    let mut entries = Vec::new();
    let mut workshop_ids = Vec::new();

    let workshop_path = resolve_workshop_dir(cs2_path);
    let local_maps_path = if cs2_path.is_empty() {
        PathBuf::new()
    } else {
        Path::new(cs2_path).join("game").join("csgo").join("maps")
    };

    // 1. Steam Workshop (730)
    if !workshop_path.as_os_str().is_empty() && workshop_path.exists() {
        if let Ok(dirs) = std::fs::read_dir(&workshop_path) {
            for d in dirs.flatten() {
                let full = d.path();
                if !full.is_dir() {
                    continue;
                }
                let Some(dname) = full.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let (size_bytes, file_count, latest_mtime, first_vpk) = dir_stats(&full);
                if size_bytes == 0 && file_count == 0 {
                    continue;
                }
                let fallback_mtime = d
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|dur| dur.as_millis() as i64)
                    .unwrap_or(0);
                workshop_ids.push(dname.to_string());
                let display = if !first_vpk.is_empty() && first_vpk != dname {
                    first_vpk
                } else {
                    format!("Workshop #{dname}")
                };
                entries.push(MapFileEntry {
                    id: format!("ws_{dname}"),
                    name: display,
                    is_workshop: true,
                    workshop_id: Some(dname.to_string()),
                    file_path: full.to_string_lossy().into_owned(),
                    size_bytes,
                    mtime_ms: if latest_mtime > 0 {
                        latest_mtime
                    } else {
                        fallback_mtime
                    },
                    file_count,
                });
            }
        }
    }

    // 2. Local community maps
    if !local_maps_path.as_os_str().is_empty() && local_maps_path.exists() {
        if let Ok(items) = std::fs::read_dir(&local_maps_path) {
            for item in items.flatten() {
                let full = item.path();
                let Some(iname) = full.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if full.is_dir() && iname.eq_ignore_ascii_case("workshop") {
                    if let Ok(ws_subs) = std::fs::read_dir(&full) {
                        for sub in ws_subs.flatten() {
                            let sub_path = sub.path();
                            if !sub_path.is_dir() {
                                continue;
                            }
                            let Some(sname) = sub_path.file_name().and_then(|n| n.to_str()) else {
                                continue;
                            };
                            let (size_bytes, file_count, latest_mtime, first_vpk) =
                                dir_stats(&sub_path);
                            if size_bytes > 0 {
                                workshop_ids.push(sname.to_string());
                                entries.push(MapFileEntry {
                                    id: format!("local_ws_{sname}"),
                                    name: if first_vpk.is_empty() {
                                        sname.to_string()
                                    } else {
                                        first_vpk
                                    },
                                    is_workshop: false,
                                    workshop_id: Some(sname.to_string()),
                                    file_path: sub_path.to_string_lossy().into_owned(),
                                    size_bytes,
                                    mtime_ms: latest_mtime,
                                    file_count,
                                });
                            }
                        }
                    }
                } else if full.is_file() {
                    let lower = iname.to_lowercase();
                    if (lower.ends_with(".vpk") || lower.ends_with(".bsp"))
                        && COMMUNITY_PREFIX_RE.is_match(iname)
                    {
                        if let Ok(meta) = item.metadata() {
                            let mtime = meta
                                .modified()
                                .ok()
                                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                .map(|d| d.as_millis() as i64)
                                .unwrap_or(0);
                            let base = iname
                                .strip_suffix(".vpk")
                                .or_else(|| iname.strip_suffix(".bsp"))
                                .unwrap_or(iname);
                            entries.push(MapFileEntry {
                                id: format!("local_file_{iname}"),
                                name: base.to_string(),
                                is_workshop: false,
                                workshop_id: None,
                                file_path: full.to_string_lossy().into_owned(),
                                size_bytes: meta.len(),
                                mtime_ms: mtime,
                                file_count: 1,
                            });
                        }
                    }
                }
            }
        }
    }

    let ws_str = workshop_path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    let local_str = if local_maps_path.exists() {
        local_maps_path.to_string_lossy().into_owned()
    } else {
        String::new()
    };

    (ws_str, local_str, entries, workshop_ids)
}

pub fn delete_map_files(paths: Vec<String>, move_to_trash: bool) -> (usize, u64, Vec<String>) {
    let mut deleted_count = 0usize;
    let mut freed_bytes = 0u64;
    let mut errors = Vec::new();

    for target_str in paths {
        let target = Path::new(&target_str);
        if !target.exists() {
            continue;
        }
        let size = if target.is_dir() {
            dir_stats(target).0
        } else {
            std::fs::metadata(target).map(|m| m.len()).unwrap_or(0)
        };

        let res = if move_to_trash {
            trash::delete(target).map_err(|e| e.to_string())
        } else if target.is_dir() {
            std::fs::remove_dir_all(target).map_err(|e| e.to_string())
        } else {
            std::fs::remove_file(target).map_err(|e| e.to_string())
        };

        match res {
            Ok(_) => {
                deleted_count += 1;
                freed_bytes += size;
            }
            Err(err) => {
                let name = target
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&target_str);
                errors.push(format!("{name}: {err}"));
            }
        }
    }

    (deleted_count, freed_bytes, errors)
}
