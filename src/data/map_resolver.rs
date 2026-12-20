use std::collections::HashMap;
use std::sync::LazyLock;
use regex::Regex;

use crate::data::MAP_FALLBACK_DICT;
use crate::models::{DifficultyLevel, MapDictValue, NormalizedCommunityServer};

#[derive(Debug, Clone, Default)]
pub struct MapLookupIndex {
    pub exact: HashMap<String, MapDictValue>,
    pub by_base: HashMap<String, MapDictValue>,
}

static SUFFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:_v\d[\w.-]*|_b\d[\w.-]*|_a\d[\w.-]*|_r\d+|_p\d*|_cs2[\w.-]*|_fys[\w.-]*|_fix\d*|_final\d*|_pro-?mod|_remake|_redux|_demo|_old|_hdr|_go|_s\d*|_l|_t|_c\d+)$")
        .unwrap()
});

static TIER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[\s_(\[（【])(?:tier|t)\s*([1-8])(?:$|[\s_)\]）】])").unwrap()
});

static PURE_TIER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:tier|t)\s*[1-8]$").unwrap());

static PURE_PAREN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[(\[（【][^)\]）】]+[)\]）】]$").unwrap());

/// Strip common CS2/CSGO version and port suffixes so variants match their base map.
pub fn normalize_map_base_name(raw: &str) -> String {
    let mut name = raw.trim().to_lowercase();
    if name.is_empty() {
        return name;
    }
    for _ in 0..4 {
        let next = SUFFIX_RE.replace(&name, "").into_owned();
        if next == name || next.len() < 3 {
            break;
        }
        name = next;
    }
    name
}

pub fn extract_difficulty_from_text(raw: &str) -> Option<DifficultyLevel> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let direct = DifficultyLevel::from_str_label(text);
    if direct != DifficultyLevel::Unknown {
        return Some(direct);
    }
    if let Some(caps) = TIER_RE.captures(text) {
        if let Some(m) = caps.get(1) {
            let n: u8 = m.as_str().parse().unwrap_or(0).clamp(1, 6);
            return Some(match n {
                1 => DifficultyLevel::Easy,
                2 => DifficultyLevel::Normal,
                3 => DifficultyLevel::Hard,
                4 => DifficultyLevel::Extreme,
                5 => DifficultyLevel::Nightmare,
                _ => DifficultyLevel::Epic,
            });
        }
    }
    for (label, level) in [
        ("史诗", DifficultyLevel::Epic),
        ("梦魇", DifficultyLevel::Nightmare),
        ("极难", DifficultyLevel::Extreme),
        ("困难", DifficultyLevel::Hard),
        ("普通", DifficultyLevel::Normal),
        ("简单", DifficultyLevel::Easy),
    ] {
        if text.contains(label) {
            return Some(level);
        }
    }
    None
}

fn is_placeholder_or_tag_only(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t == "暂无译名" || t == "-" {
        return true;
    }
    if PURE_TIER_RE.is_match(t) {
        return true;
    }
    PURE_PAREN_RE.is_match(t)
}

fn merge_entry(
    target: &mut HashMap<String, MapDictValue>,
    key: String,
    cn: &str,
    diff: &str,
    prefer_new: bool,
) {
    if key.is_empty() {
        return;
    }
    let clean_cn = if !cn.is_empty() && !is_placeholder_or_tag_only(cn) {
        cn.trim().to_string()
    } else {
        String::new()
    };
    let clean_diff = extract_difficulty_from_text(diff)
        .map(|d| d.label().to_string())
        .unwrap_or_default();
    if clean_cn.is_empty() && clean_diff.is_empty() {
        return;
    }

    match target.get_mut(&key) {
        None => {
            target.insert(
                key,
                MapDictValue {
                    map_name_cn: clean_cn,
                    difficulty: clean_diff,
                },
            );
        }
        Some(prev) => {
            if prefer_new {
                if !clean_cn.is_empty() {
                    prev.map_name_cn = clean_cn;
                }
                if !clean_diff.is_empty() {
                    prev.difficulty = clean_diff;
                }
            } else {
                if prev.map_name_cn.is_empty() && !clean_cn.is_empty() {
                    prev.map_name_cn = clean_cn;
                }
                if prev.difficulty.is_empty() && !clean_diff.is_empty() {
                    prev.difficulty = clean_diff;
                }
            }
        }
    }
}

pub fn build_map_lookup_index(
    remote_map_dict: &HashMap<String, MapDictValue>,
    live_servers: &[NormalizedCommunityServer],
) -> MapLookupIndex {
    let mut exact = HashMap::new();
    let mut by_base = HashMap::new();

    for (k, v) in MAP_FALLBACK_DICT.iter() {
        let key = k.to_lowercase();
        let base = normalize_map_base_name(&key);
        merge_entry(&mut exact, key, &v.map_name_cn, &v.difficulty, false);
        merge_entry(&mut by_base, base, &v.map_name_cn, &v.difficulty, false);
    }

    for (k, v) in remote_map_dict.iter() {
        let key = k.to_lowercase();
        let base = normalize_map_base_name(&key);
        merge_entry(&mut exact, key, &v.map_name_cn, &v.difficulty, true);
        merge_entry(&mut by_base, base, &v.map_name_cn, &v.difficulty, false);
    }

    for s in live_servers {
        let key = s.map.trim().to_lowercase();
        if key.is_empty() {
            continue;
        }
        let inferred_diff = if !s.map_difficulty.is_empty() {
            s.map_difficulty.clone()
        } else {
            extract_difficulty_from_text(&s.map_display_name)
                .map(|d| d.label().to_string())
                .unwrap_or_default()
        };
        let base = normalize_map_base_name(&key);
        merge_entry(&mut exact, key, &s.map_display_name, &inferred_diff, false);
        merge_entry(
            &mut by_base,
            base,
            &s.map_display_name,
            &inferred_diff,
            false,
        );
    }

    MapLookupIndex { exact, by_base }
}

fn resolve_pattern_fallback(lower_map: &str) -> Option<(&'static str, &'static str)> {
    if lower_map.is_empty() {
        return None;
    }
    if lower_map.contains("lobby") || lower_map.contains("_home") {
        if lower_map.starts_with("fys_") {
            return Some(("风云社大厅", "简单"));
        }
        if lower_map.starts_with("zed_") {
            return Some(("乐园大厅", "简单"));
        }
        if lower_map.starts_with("exg_") {
            return Some(("EXG 大厅", "简单"));
        }
        return Some(("社区大厅", "简单"));
    }
    None
}

pub fn resolve_map_meta(
    map_name: &str,
    raw_display_name: Option<&str>,
    raw_difficulty: Option<&str>,
    index: &MapLookupIndex,
) -> (String, DifficultyLevel) {
    let lower = map_name.trim().to_lowercase();
    let base = normalize_map_base_name(&lower);
    let exact_hit = if !lower.is_empty() {
        index.exact.get(&lower)
    } else {
        None
    };
    let base_hit = if !base.is_empty() {
        index.by_base.get(&base)
    } else {
        None
    };
    let pattern_hit = resolve_pattern_fallback(&lower);

    let trimmed_raw_cn = raw_display_name.unwrap_or("").trim();
    let dict_cn = exact_hit
        .filter(|v| !v.map_name_cn.is_empty())
        .map(|v| v.map_name_cn.as_str())
        .or_else(|| {
            base_hit
                .filter(|v| !v.map_name_cn.is_empty())
                .map(|v| v.map_name_cn.as_str())
        })
        .or_else(|| pattern_hit.map(|p| p.0))
        .unwrap_or("");

    let final_cn = if !trimmed_raw_cn.is_empty() && trimmed_raw_cn != "暂无译名" {
        if is_placeholder_or_tag_only(trimmed_raw_cn) {
            if !dict_cn.is_empty() {
                format!("{dict_cn} {trimmed_raw_cn}")
            } else {
                trimmed_raw_cn.to_string()
            }
        } else {
            trimmed_raw_cn.to_string()
        }
    } else {
        dict_cn.to_string()
    };

    let difficulty = raw_difficulty
        .and_then(extract_difficulty_from_text)
        .or_else(|| extract_difficulty_from_text(trimmed_raw_cn))
        .or_else(|| exact_hit.and_then(|v| extract_difficulty_from_text(&v.difficulty)))
        .or_else(|| base_hit.and_then(|v| extract_difficulty_from_text(&v.difficulty)))
        .or_else(|| pattern_hit.and_then(|p| extract_difficulty_from_text(p.1)))
        .unwrap_or(DifficultyLevel::Unknown);

    (final_cn, difficulty)
}
