use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use reqwest::Client;
use serde_json::Value;

use crate::models::{CommunityId, ExgOnlineStatPoint, MapDictValue, NormalizedCommunityServer};

const EXG_SERVER_LIST_URL: &str = "https://list.darkrp.cn:9000/ServerList/CurrentStatus";
const EXG_ONLINE_STATS_URL: &str = "https://api.darkrp.cn/api/onlineStats";
const EXG_MAP_LISTS_URL: &str = "https://api.darkrp.cn/api/mapLists";
const ZED_SERVER_LIST_URL: &str = "https://s.zombieden.cn/api/open/servers";
const FYS_SERVER_LIST_URL: &str = "https://cs2.upkk.com/api/servers/search?q=FyS";
const LOCAL_EXG_FALLBACK: &str = r"C:\Users\keita\OneDrive\Game\CSGO\exg小助手\server.json";

static TIER_TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|[\s_])(?:tier|t)\s*([1-8])\b").unwrap());
static PURE_TIER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:tier|t)\s*[1-8]$").unwrap());
static ZED_HOST_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^([a-z0-9-]+)\.zombieden\.cn$").unwrap());

fn difficulty_from_num(n: i64) -> &'static str {
    match n {
        1 => "简单",
        2 => "普通",
        3 => "困难",
        4 => "极难",
        5 => "梦魇",
        6 => "史诗",
        _ => "",
    }
}

pub fn build_http_client() -> Client {
    Client::builder()
        .user_agent("99x-launcher/2.0")
        .timeout(Duration::from_secs(7))
        .build()
        .unwrap_or_else(|_| Client::new())
}

fn classify_exg_group(id: &str, sort: i32, display_name: &str) -> (&'static str, i32) {
    let lower_id = id.to_lowercase();
    let lower_name = display_name.to_lowercase();

    if lower_id.starts_with("cs2ze") && !lower_id.starts_with("cs2zepve") {
        if sort >= 1100 || (!display_name.contains("装备") && lower_name.contains("ze")) {
            return ("ZE 经典服", 2);
        }
        return ("ZE 装备服", 1);
    }
    if lower_id.starts_with("cs2zepve") || lower_name.contains("pve") {
        return ("PVE 合作模式", 3);
    }
    if lower_id.starts_with("cs2home") || display_name.contains("挂机") {
        return ("挂机大厅", 4);
    }
    if lower_id.starts_with("cs2ph") || display_name.contains("躲猫猫") {
        return ("躲猫猫", 5);
    }
    if lower_name.contains("surf") || display_name.contains("滑翔") {
        return ("SURF 滑翔", 6);
    }
    if lower_id.starts_with("cs2mg") || lower_name.contains("mg") {
        return ("MG 娱乐闯关", 7);
    }
    ("其他 EXG 服", 8)
}

fn classify_fys_group(name: &str, map: &str, category: &str) -> (&'static str, i32) {
    let n = name.to_lowercase();
    let m = map.to_lowercase();
    let c = category.to_lowercase();
    if n.contains("僵尸逃跑") || n.contains("ze") || m.starts_with("ze_") || c.contains("zombie") {
        return ("FYS 僵尸逃跑 (ZE)", 1);
    }
    if n.contains("大厅") || m.contains("lobby") {
        return ("FYS 闲聊大厅", 2);
    }
    if n.contains("mg") || n.contains("娱乐") || m.starts_with("mg_") {
        return ("FYS MG 娱乐", 3);
    }
    if n.contains("连跳") || n.contains("bhop") || m.starts_with("bhop_") {
        return ("FYS BHOP 连跳", 4);
    }
    if n.contains("滑翔") || n.contains("surf") || m.starts_with("surf_") {
        return ("FYS SURF 滑翔", 5);
    }
    ("FYS 其他玩法", 6)
}

fn parse_host_port(raw: &str) -> (String, u16) {
    let cleaned = raw.trim();
    if let Some(idx) = cleaned.rfind(':') {
        let host = cleaned[..idx].to_string();
        let port = cleaned[idx + 1..].parse::<u16>().unwrap_or(27015);
        (host, port)
    } else {
        (cleaned.to_string(), 27015)
    }
}

fn extract_difficulty_from_tags(tags: &[String]) -> String {
    for raw_tag in tags {
        let t = raw_tag.trim();
        if t.is_empty() {
            continue;
        }
        for label in ["史诗", "梦魇", "极难", "困难", "普通", "简单"] {
            if t.contains(label) {
                return label.to_string();
            }
        }
        if t.contains("进阶") {
            return "困难".to_string();
        }
        if let Some(caps) = TIER_TAG_RE.captures(t) {
            if let Some(m) = caps.get(1) {
                let n = m.as_str().parse::<i64>().unwrap_or(0).clamp(1, 6);
                let label = difficulty_from_num(n);
                if !label.is_empty() {
                    return label.to_string();
                }
            }
        }
    }
    String::new()
}

fn extract_zed_node_label(raw_host: &str) -> String {
    let host = raw_host.trim().split(':').next().unwrap_or("");
    if let Some(caps) = ZED_HOST_RE.captures(host) {
        if let Some(m) = caps.get(1) {
            return format!("ZED · {}", m.as_str());
        }
    }
    "ZED 节点".to_string()
}

fn val_str<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn val_i64(v: &Value, key: &str, default: i64) -> i64 {
    v.get(key)
        .and_then(|x| {
            x.as_i64()
                .or_else(|| x.as_u64().map(|u| u as i64))
                .or_else(|| x.as_str().and_then(|s| s.parse::<i64>().ok()))
        })
        .unwrap_or(default)
}

pub async fn fetch_exg_servers(client: &Client) -> Vec<NormalizedCommunityServer> {
    let mut raw_list: Vec<Value> = Vec::new();
    let fetched = client
        .get(EXG_SERVER_LIST_URL)
        .header("Cache-Control", "no-cache")
        .timeout(Duration::from_millis(5500))
        .send()
        .await;

    if let Ok(resp) = fetched {
        if resp.status().is_success() {
            if let Ok(Value::Array(arr)) = resp.json::<Value>().await {
                raw_list = arr
                    .into_iter()
                    .filter(|item| {
                        item.get("Server")
                            .and_then(|s| s.get("Category"))
                            .and_then(Value::as_str)
                            == Some("cs2")
                    })
                    .collect();
            }
        }
    }

    if raw_list.is_empty() && Path::new(LOCAL_EXG_FALLBACK).exists() {
        if let Ok(txt) = std::fs::read_to_string(LOCAL_EXG_FALLBACK) {
            if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                if let Some(arr) = val.get("serverList").and_then(Value::as_array) {
                    raw_list = arr.clone();
                }
            }
        }
    }

    let mut out = Vec::with_capacity(raw_list.len());
    for item in raw_list {
        let Some(srv) = item.get("Server") else {
            continue;
        };
        let st = item.get("Status").unwrap_or(&Value::Null);
        let srv_id = val_str(srv, "Id");
        let sort = val_i64(srv, "Sort", 9999) as i32;
        let ip = val_str(srv, "Ip").to_string();
        if ip.is_empty() {
            continue;
        }
        let port = val_i64(srv, "Port", 27015) as u16;
        let dn_cn = val_str(srv, "DisplayNameCN");
        let dn = val_str(srv, "DisplayName");
        let classify_label = if !dn_cn.is_empty() { dn_cn } else { dn };
        let (group, group_order) = classify_exg_group(srv_id, sort, classify_label);

        let display_name = if !dn.is_empty() {
            dn.to_string()
        } else if !dn_cn.is_empty() {
            dn_cn.to_string()
        } else {
            format!("{ip}:{port}")
        };

        let full_title = {
            let ft = val_str(st, "FullTitle");
            if !ft.is_empty() {
                ft.to_string()
            } else if !dn_cn.is_empty() {
                dn_cn.to_string()
            } else {
                display_name.clone()
            }
        };

        let region = {
            let r = val_str(srv, "Region");
            if r.is_empty() { "山东" } else { r }.to_string()
        };
        let max_players = val_i64(st, "MaxPlayers", 0).max(0) as u32;
        let online = max_players > 0;
        let map_workshop_id = val_i64(st, "MapWorkshopId", 0)
            .max(val_i64(srv, "WorkshopId", 0))
            .max(0) as u64;

        out.push(NormalizedCommunityServer {
            id: format!("exg_{srv_id}"),
            community: CommunityId::Exg,
            group: group.to_string(),
            group_order,
            sort,
            display_name,
            full_title,
            ip,
            port,
            region,
            online,
            players: val_i64(st, "CurrentPlayers", 0).max(0) as u32,
            max_players: if max_players > 0 { max_players } else { 64 },
            bots: val_i64(st, "CurrentBots", 0).max(0) as u32,
            map: val_str(st, "Map").to_string(),
            map_display_name: val_str(st, "MapDisplayName").to_string(),
            map_difficulty: val_str(st, "MapDifficulty").to_string(),
            map_workshop_id,
            ping: -1,
            tags: Vec::new(),
        });
    }
    out
}

pub async fn fetch_zed_servers(client: &Client) -> Vec<NormalizedCommunityServer> {
    let Ok(resp) = client
        .get(ZED_SERVER_LIST_URL)
        .header("Cache-Control", "no-cache")
        .timeout(Duration::from_secs(6))
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(data) = json.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for (cat_idx, cat) in data.iter().enumerate() {
        let raw_label = val_str(cat, "label");
        let group_name = if !raw_label.is_empty() {
            raw_label.strip_prefix("CS2-").unwrap_or(raw_label)
        } else {
            let cid = val_str(cat, "id");
            if cid.is_empty() { "ZED 服务器" } else { cid }
        }
        .to_string();

        let Some(servers) = cat.get("servers").and_then(Value::as_array) else {
            continue;
        };

        for (idx, s) in servers.iter().enumerate() {
            let app_id = val_i64(s, "appId", 730);
            if app_id != 0 && app_id != 730 {
                continue;
            }
            let raw_conn = {
                let c = val_str(s, "connectIp");
                if !c.is_empty() { c } else { val_str(s, "ip") }
            };
            let (ip, port) = parse_host_port(raw_conn);
            if ip.is_empty() {
                continue;
            }

            let raw_map_name = val_str(s, "mapName").trim();
            let map_cn = if !raw_map_name.is_empty()
                && raw_map_name != "暂无译名"
                && !PURE_TIER_RE.is_match(raw_map_name)
            {
                raw_map_name.to_string()
            } else {
                String::new()
            };

            let tags: Vec<String> = s
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|t| t.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            let mut difficulty = extract_difficulty_from_tags(&tags);
            if difficulty.is_empty() && !raw_map_name.is_empty() {
                difficulty = extract_difficulty_from_tags(&[raw_map_name.to_string()]);
            }

            let sid = s
                .get("id")
                .and_then(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                })
                .unwrap_or_else(|| format!("{ip}_{port}"));

            let title = val_str(s, "title");
            let raw_ip_str = val_str(s, "ip");
            let display_name = if !title.is_empty() {
                title.to_string()
            } else if !raw_ip_str.is_empty() {
                raw_ip_str.to_string()
            } else {
                format!("{ip}:{port}")
            };

            let max_p = val_i64(s, "maxPlayers", 0).max(0) as u32;
            result.push(NormalizedCommunityServer {
                id: format!("zed_{sid}"),
                community: CommunityId::Zed,
                group: group_name.clone(),
                group_order: (cat_idx + 1) as i32,
                sort: (cat_idx * 100 + idx) as i32,
                display_name,
                full_title: title.to_string(),
                ip,
                port,
                region: extract_zed_node_label(raw_ip_str),
                online: max_p > 0,
                players: val_i64(s, "players", 0).max(0) as u32,
                max_players: if max_p > 0 { max_p } else { 64 },
                bots: 0,
                map: val_str(s, "map").to_string(),
                map_display_name: map_cn,
                map_difficulty: difficulty,
                map_workshop_id: 0,
                ping: -1,
                tags,
            });
        }
    }
    result
}

pub async fn fetch_fys_servers(client: &Client) -> Vec<NormalizedCommunityServer> {
    let Ok(resp) = client
        .get(FYS_SERVER_LIST_URL)
        .header("Cache-Control", "no-cache")
        .timeout(Duration::from_millis(6500))
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(list) = json.get("servers").and_then(Value::as_array) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (idx, s) in list.iter().enumerate() {
        let ip = val_str(s, "ip").to_string();
        let port = val_i64(s, "port", 0) as u16;
        if ip.is_empty() || port == 0 {
            continue;
        }
        let raw_name = val_str(s, "name");
        let clean_name = raw_name
            .trim_start_matches("❤️")
            .trim()
            .to_string();
        let display_name = if clean_name.is_empty() {
            format!("{ip}:{port}")
        } else {
            clean_name
        };
        let map_name = val_str(s, "map_name").to_string();
        let category = val_str(s, "category");
        let (group, order) = classify_fys_group(&display_name, &map_name, category);

        let sid = s
            .get("id")
            .and_then(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.as_i64().map(|n| n.to_string()))
            })
            .unwrap_or_else(|| format!("{ip}_{port}"));

        let is_online = s.get("online").and_then(Value::as_bool).unwrap_or(false)
            && !s
                .get("server_offline")
                .and_then(Value::as_bool)
                .unwrap_or(false);

        let players = s
            .get("real_players")
            .and_then(|v| v.as_u64())
            .or_else(|| s.get("players").and_then(|v| v.as_u64()))
            .unwrap_or(0) as u32;

        out.push(NormalizedCommunityServer {
            id: format!("fys_{sid}"),
            community: CommunityId::Fys,
            group: group.to_string(),
            group_order: order,
            sort: order * 100 + idx as i32,
            display_name: display_name.clone(),
            full_title: if raw_name.is_empty() {
                display_name
            } else {
                raw_name.to_string()
            },
            ip,
            port,
            region: "风云社多线".to_string(),
            online: is_online,
            players,
            max_players: val_i64(s, "max_players", 64).max(0) as u32,
            bots: val_i64(s, "bots", 0).max(0) as u32,
            map: map_name,
            map_display_name: val_str(s, "mapnamecn").to_string(),
            map_difficulty: String::new(),
            map_workshop_id: 0,
            ping: -1,
            tags: Vec::new(),
        });
    }
    out
}

pub async fn fetch_community_servers(
    client: &Client,
    community: CommunityId,
) -> Vec<NormalizedCommunityServer> {
    match community {
        CommunityId::Exg => fetch_exg_servers(client).await,
        CommunityId::Zed => fetch_zed_servers(client).await,
        CommunityId::Fys => fetch_fys_servers(client).await,
    }
}

pub async fn fetch_exg_online_stats(client: &Client) -> Vec<ExgOnlineStatPoint> {
    let Ok(resp) = client
        .get(EXG_ONLINE_STATS_URL)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let Some(arr) = json.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|pt| serde_json::from_value::<ExgOnlineStatPoint>(pt.clone()).ok())
        .collect()
}

pub async fn fetch_exg_map_dict(client: &Client) -> HashMap<String, MapDictValue> {
    let Ok(resp) = client
        .get(EXG_MAP_LISTS_URL)
        .timeout(Duration::from_secs(7))
        .send()
        .await
    else {
        return HashMap::new();
    };
    if !resp.status().is_success() {
        return HashMap::new();
    }
    let Ok(json) = resp.json::<Value>().await else {
        return HashMap::new();
    };
    let Some(arr) = json.get("data").and_then(Value::as_array) else {
        return HashMap::new();
    };

    let mut dict = HashMap::new();
    for m in arr {
        let map_name = val_str(m, "mapName");
        if map_name.is_empty() {
            continue;
        }
        let raw_cn = val_str(m, "mapNameCN");
        let map_name_cn = if !raw_cn.is_empty() && raw_cn != "暂无译名" {
            raw_cn.to_string()
        } else {
            String::new()
        };
        let diff_num = val_i64(m, "difficulty", 0);
        let difficulty = difficulty_from_num(diff_num).to_string();
        dict.insert(
            map_name.to_lowercase(),
            MapDictValue {
                map_name_cn,
                difficulty,
            },
        );
    }
    dict
}

#[allow(dead_code)]
pub fn import_from_exg_assistant_json(file_path: &Path) -> Vec<(String, String, u16, String)> {
    let Ok(content) = std::fs::read_to_string(file_path) else {
        return Vec::new();
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&content) else {
        return Vec::new();
    };
    let list = if let Some(arr) = parsed.as_array() {
        arr
    } else if let Some(arr) = parsed.get("serverList").and_then(Value::as_array) {
        arr
    } else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for item in list {
        let Some(srv) = item.get("Server") else {
            continue;
        };
        let ip = val_str(srv, "Ip");
        let port = val_i64(srv, "Port", 0) as u16;
        if ip.is_empty() || port == 0 {
            continue;
        }
        let name = {
            let d = val_str(srv, "DisplayName");
            if d.is_empty() {
                format!("{ip}:{port}")
            } else {
                d.to_string()
            }
        };
        let region = {
            let r = val_str(srv, "Region");
            if r.is_empty() { "导入" } else { r }.to_string()
        };
        out.push((name, ip.to_string(), port, region));
    }
    out
}
