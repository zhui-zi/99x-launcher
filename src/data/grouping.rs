use std::collections::HashMap;
use gpui_kit::{Hsla, Rgba};

use crate::models::{DifficultyLevel, ServerItem, SortMode};

#[inline]
pub fn rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Hsla {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
    .into()
}

#[inline]
pub fn rgb_u8(r: u8, g: u8, b: u8) -> Hsla {
    rgba_u8(r, g, b, 255)
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct DifficultyVisual {
    pub bg: Hsla,
    pub text: Hsla,
    pub border: Hsla,
    pub dot: Hsla,
    pub chart: Hsla,
}

pub fn difficulty_visual(diff: DifficultyLevel, dark: bool) -> DifficultyVisual {
    match diff {
        DifficultyLevel::Easy => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(16, 185, 129, 36),
                    text: rgb_u8(110, 231, 183),
                    border: rgba_u8(16, 185, 129, 76),
                    dot: rgb_u8(52, 211, 153),
                    chart: rgb_u8(52, 211, 153),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(236, 253, 245),
                    text: rgb_u8(4, 120, 87),
                    border: rgb_u8(167, 243, 208),
                    dot: rgb_u8(16, 185, 129),
                    chart: rgb_u8(16, 185, 129),
                }
            }
        }
        DifficultyLevel::Normal => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(59, 130, 246, 38),
                    text: rgb_u8(147, 197, 253),
                    border: rgba_u8(59, 130, 246, 76),
                    dot: rgb_u8(96, 165, 250),
                    chart: rgb_u8(96, 165, 250),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(239, 246, 255),
                    text: rgb_u8(29, 78, 216),
                    border: rgb_u8(191, 219, 254),
                    dot: rgb_u8(59, 130, 246),
                    chart: rgb_u8(59, 130, 246),
                }
            }
        }
        DifficultyLevel::Hard => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(245, 158, 11, 38),
                    text: rgb_u8(252, 211, 77),
                    border: rgba_u8(245, 158, 11, 76),
                    dot: rgb_u8(251, 191, 36),
                    chart: rgb_u8(251, 191, 36),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(255, 251, 235),
                    text: rgb_u8(180, 83, 9),
                    border: rgb_u8(253, 230, 138),
                    dot: rgb_u8(245, 158, 11),
                    chart: rgb_u8(245, 158, 11),
                }
            }
        }
        DifficultyLevel::Extreme => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(249, 115, 22, 40),
                    text: rgb_u8(253, 186, 116),
                    border: rgba_u8(249, 115, 22, 80),
                    dot: rgb_u8(251, 146, 60),
                    chart: rgb_u8(251, 146, 60),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(255, 247, 237),
                    text: rgb_u8(194, 65, 12),
                    border: rgb_u8(254, 215, 170),
                    dot: rgb_u8(249, 115, 22),
                    chart: rgb_u8(249, 115, 22),
                }
            }
        }
        DifficultyLevel::Nightmare => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(244, 63, 94, 42),
                    text: rgb_u8(253, 164, 175),
                    border: rgba_u8(244, 63, 94, 82),
                    dot: rgb_u8(251, 113, 133),
                    chart: rgb_u8(251, 113, 133),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(255, 241, 242),
                    text: rgb_u8(190, 18, 60),
                    border: rgb_u8(254, 205, 211),
                    dot: rgb_u8(244, 63, 94),
                    chart: rgb_u8(244, 63, 94),
                }
            }
        }
        DifficultyLevel::Epic => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(168, 85, 247, 42),
                    text: rgb_u8(216, 180, 254),
                    border: rgba_u8(168, 85, 247, 82),
                    dot: rgb_u8(192, 132, 252),
                    chart: rgb_u8(192, 132, 252),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(250, 245, 255),
                    text: rgb_u8(126, 34, 206),
                    border: rgb_u8(233, 213, 255),
                    dot: rgb_u8(168, 85, 247),
                    chart: rgb_u8(168, 85, 247),
                }
            }
        }
        DifficultyLevel::Unknown => {
            if dark {
                DifficultyVisual {
                    bg: rgba_u8(148, 163, 184, 30),
                    text: rgb_u8(148, 163, 184),
                    border: rgba_u8(148, 163, 184, 50),
                    dot: rgb_u8(148, 163, 184),
                    chart: rgb_u8(148, 163, 184),
                }
            } else {
                DifficultyVisual {
                    bg: rgb_u8(241, 245, 249),
                    text: rgb_u8(100, 116, 139),
                    border: rgb_u8(226, 232, 240),
                    dot: rgb_u8(148, 163, 184),
                    chart: rgb_u8(148, 163, 184),
                }
            }
        }
    }
}

pub fn ping_color(ping: i32, dark: bool) -> Hsla {
    if ping <= 0 {
        rgb_u8(128, 138, 154)
    } else if ping < 45 {
        if dark {
            rgb_u8(52, 211, 153)
        } else {
            rgb_u8(5, 150, 105)
        }
    } else if ping < 90 {
        if dark {
            rgb_u8(251, 191, 36)
        } else {
            rgb_u8(217, 119, 6)
        }
    } else if dark {
        rgb_u8(251, 113, 133)
    } else {
        rgb_u8(225, 29, 72)
    }
}

pub fn format_duration(seconds: u32) -> String {
    if seconds < 60 {
        return format!("{seconds}秒");
    }
    let mins = seconds / 60;
    if mins < 60 {
        return format!("{mins}分钟");
    }
    let hrs = mins / 60;
    let rem = mins % 60;
    format!("{hrs}小时{rem}分")
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx >= 2 {
        format!("{val:.2} {}", UNITS[idx])
    } else {
        format!("{val:.0} {}", UNITS[idx])
    }
}

pub fn sort_servers(servers: &mut [ServerItem], sort_by: SortMode) {
    servers.sort_by(|a, b| {
        // Keep online servers above offline servers
        if a.online != b.online {
            return if a.online {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        match sort_by {
            SortMode::PlayersDesc => b.players.cmp(&a.players).then_with(|| a.sort.cmp(&b.sort)),
            SortMode::PlayersAsc => a.players.cmp(&b.players).then_with(|| a.sort.cmp(&b.sort)),
            SortMode::PingAsc => {
                let pa = if a.ping > 0 { a.ping } else { 9999 };
                let pb = if b.ping > 0 { b.ping } else { 9999 };
                pa.cmp(&pb).then_with(|| b.players.cmp(&a.players))
            }
            SortMode::Difficulty => b
                .map_difficulty
                .rank()
                .cmp(&a.map_difficulty.rank())
                .then_with(|| b.players.cmp(&a.players)),
            SortMode::Default => a.sort.cmp(&b.sort),
        }
    });
}

#[derive(Debug, Clone)]
pub struct ServerGroupBucket {
    pub name: String,
    pub order: i32,
    pub servers: Vec<ServerItem>,
    pub total_players: u32,
    pub total_capacity: u32,
    pub online_count: usize,
}

pub fn group_servers(
    servers: Vec<ServerItem>,
    sort_by: SortMode,
    sort_in_group: bool,
) -> Vec<ServerGroupBucket> {
    if servers.is_empty() {
        return Vec::new();
    }
    if !sort_in_group {
        let mut sorted = servers;
        sort_servers(&mut sorted, sort_by);
        let total_players = sorted.iter().map(|s| s.players).sum();
        let total_capacity = sorted.iter().map(|s| s.max_players).sum();
        let online_count = sorted.iter().filter(|s| s.online).count();
        return vec![ServerGroupBucket {
            name: "全部服务器（全局排序）".to_string(),
            order: 0,
            servers: sorted,
            total_players,
            total_capacity,
            online_count,
        }];
    }

    let mut map: HashMap<String, ServerGroupBucket> = HashMap::new();
    for s in servers {
        let bucket = map
            .entry(s.group.clone())
            .or_insert_with(|| ServerGroupBucket {
                name: s.group.clone(),
                order: s.group_order,
                servers: Vec::new(),
                total_players: 0,
                total_capacity: 0,
                online_count: 0,
            });
        bucket.total_players += s.players;
        bucket.total_capacity += s.max_players;
        if s.online {
            bucket.online_count += 1;
        }
        bucket.servers.push(s);
    }

    let mut buckets: Vec<ServerGroupBucket> = map.into_values().collect();
    buckets.sort_by_key(|b| b.order);
    for b in &mut buckets {
        sort_servers(&mut b.servers, sort_by);
    }
    buckets
}
