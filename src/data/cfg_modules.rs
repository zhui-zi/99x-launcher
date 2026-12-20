use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use chrono::Utc;
use regex::Regex;

use crate::models::{CfgCmdPreset, CfgProfileId};

pub const KAOMOJI_CUSTOM_PREFIX: &str = "kaomoji_custom_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KaomojiChatChannel {
    Say,
    SayTeam,
}

impl KaomojiChatChannel {
    pub fn as_cmd(self) -> &'static str {
        match self {
            KaomojiChatChannel::Say => "say",
            KaomojiChatChannel::SayTeam => "say_team",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedBind {
    pub key: String,
    pub command: String,
    pub line_index: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct InstalledCfgModule {
    pub preset_id: String,
    pub preset: CfgCmdPreset,
    pub start_line: usize,
    pub end_line: usize,
    pub is_marked: bool,
    pub bound_key: String,
    pub bound_param: Option<String>,
    pub raw_block: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CfgAnalysisResult {
    pub binds: HashMap<String, ParsedBind>,
    pub duplicate_keys: Vec<String>,
    pub by_preset_id: HashMap<String, InstalledCfgModule>,
    pub installed_list: Vec<InstalledCfgModule>,
    pub unmatched_binds: Vec<ParsedBind>,
}

static BIND_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)^\s*bind\s+"?([^"\s]+)"?\s+(?:"([^"]*)"|(\S+))"#).unwrap()
});

static BLOCK_START_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*//\s*>>>\s*\[99x:([^\]]+)\](.*)$").unwrap());

static BLOCK_END_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*//\s*<<<\s*\[99x:([^\]]+)\]\s*$").unwrap());

static ALIAS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^\s*alias\s+"?([^"\s]+)"?"#).unwrap());

static UNATTACK_BIND_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^\s*bind\s+"?[^"\s]+"?\s+"?-attack"?"#).unwrap());

static SAY_PREFIX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^say(?:_team)?\s*").unwrap());

/// Sanitize chat text so CS2 Source 2 bind quotes and semicolon separators do not break.
pub fn sanitize_cs2_say_text(raw: &str) -> (String, bool) {
    let normalized = raw
        .chars()
        .map(|c| if c == '\r' || c == '\n' || c == '\t' { ' ' } else { c })
        .collect::<String>();
    let normalized = normalized.trim().to_string();
    let cleaned = normalized.replace('"', "'").replace(';', "；");
    let sanitized = cleaned != normalized;
    (cleaned, sanitized)
}

pub fn create_custom_kaomoji_preset(
    kaomoji_text: &str,
    channel: KaomojiChatChannel,
    id: Option<String>,
) -> CfgCmdPreset {
    let final_id = id.unwrap_or_else(|| {
        let ts = Utc::now().timestamp_millis();
        format!("{KAOMOJI_CUSTOM_PREFIX}{ts:x}")
    });
    let is_team = channel == KaomojiChatChannel::SayTeam;
    CfgCmdPreset {
        id: final_id,
        profile: "common".to_string(),
        category: "颜文字表情".to_string(),
        sub_group: Some("自定义颜文字".to_string()),
        label: if is_team {
            "队内颜文字".to_string()
        } else {
            "自定义颜文字".to_string()
        },
        cmd_display: kaomoji_text.to_string(),
        desc: if is_team {
            "队内聊天 (say_team) 发送自定义颜文字表情".to_string()
        } else {
            "全局聊天 (say) 发送自定义颜文字表情".to_string()
        },
        note: None,
        default_key: String::new(),
        command: format!("{} {}", channel.as_cmd(), kaomoji_text),
        is_direct_cvar: false,
        is_key_template: false,
        bind_match_cmd: None,
        has_param: false,
        param_label: None,
        param_placeholder: None,
        default_param: None,
        param_required: false,
        param_is_key: false,
    }
}

fn build_custom_kaomoji_preset_from_block(
    preset_id: &str,
    block_lines: &[&str],
) -> Option<CfgCmdPreset> {
    for line in block_lines {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        if let Some(caps) = BIND_RE.captures(t) {
            let cmd = caps
                .get(2)
                .or_else(|| caps.get(3))
                .map(|m| m.as_str().trim())
                .unwrap_or("");
            if cmd.is_empty() {
                continue;
            }
            let lower = cmd.to_lowercase();
            let channel = if lower.starts_with("say_team") {
                KaomojiChatChannel::SayTeam
            } else {
                KaomojiChatChannel::Say
            };
            let text = SAY_PREFIX_RE.replace(cmd, "").trim().to_string();
            let display = if text.is_empty() {
                cmd.to_string()
            } else {
                text
            };
            return Some(create_custom_kaomoji_preset(
                &display,
                channel,
                Some(preset_id.to_string()),
            ));
        }
    }
    None
}

pub fn parse_all_binds(cfg_text: &str) -> (HashMap<String, ParsedBind>, Vec<ParsedBind>, Vec<String>) {
    let mut binds = HashMap::new();
    let mut all_bind_lines = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();

    for (idx, line) in cfg_text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if let Some(caps) = BIND_RE.captures(trimmed) {
            let key = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
            let command = caps
                .get(2)
                .or_else(|| caps.get(3))
                .map(|m| m.as_str())
                .unwrap_or("")
                .to_string();
            let entry = ParsedBind {
                key: key.clone(),
                command,
                line_index: idx,
            };
            all_bind_lines.push(entry.clone());
            let lower = key.to_lowercase();
            *counts.entry(lower.clone()).or_insert(0) += 1;
            binds.insert(lower, entry);
        }
    }

    let duplicate_keys = counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(k, _)| k)
        .collect();

    (binds, all_bind_lines, duplicate_keys)
}

fn extract_module_meta_from_block(
    preset: &CfgCmdPreset,
    block_lines: &[&str],
) -> (String, Option<String>) {
    let mut bound_key = String::new();
    let mut bound_param: Option<String> = None;

    let mut bind_lines: Vec<(String, String)> = Vec::new();
    for line in block_lines {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") {
            continue;
        }
        if let Some(caps) = BIND_RE.captures(t) {
            let key = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string();
            let cmd = caps
                .get(2)
                .or_else(|| caps.get(3))
                .map(|m| m.as_str())
                .unwrap_or("")
                .to_string();
            bind_lines.push((key, cmd));
        }
    }

    if preset.is_direct_cvar {
        if preset.has_param && preset.command.contains("{{PARAM}}") {
            let prefix = preset.command.split("{{PARAM}}").next().unwrap_or("").trim();
            let prefix_lower = prefix.to_lowercase();
            for line in block_lines {
                let t = line.trim();
                if !t.is_empty()
                    && !t.starts_with("//")
                    && t.to_lowercase().starts_with(&prefix_lower)
                {
                    bound_param = Some(t[prefix.len()..].trim().to_string());
                    break;
                }
            }
        }
        return (String::new(), bound_param);
    }

    if preset.is_key_template {
        let match_target = preset
            .bind_match_cmd
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let primary_idx = bind_lines
            .iter()
            .position(|(_, cmd)| !match_target.is_empty() && cmd.trim().to_lowercase() == match_target)
            .or_else(|| if bind_lines.is_empty() { None } else { Some(0) });

        if let Some(pidx) = primary_idx {
            bound_key = bind_lines[pidx].0.clone();
            if preset.has_param && preset.param_is_key {
                if let Some((k, _)) = bind_lines
                    .iter()
                    .enumerate()
                    .find(|(i, _)| *i != pidx)
                    .map(|(_, pair)| pair)
                {
                    bound_param = Some(k.clone());
                }
            }
        }

        if preset.has_param && !preset.param_is_key && preset.command.contains("{{PARAM}}") {
            if let Some(template_line) = preset.command.lines().find(|l| l.contains("{{PARAM}}")) {
                let mut parts = template_line.splitn(2, "{{PARAM}}");
                let before = parts.next().unwrap_or("");
                let after = parts.next().unwrap_or("");
                for line in block_lines {
                    if let Some(idx_b) = line.find(before) {
                        let rest = &line[idx_b + before.len()..];
                        let extracted = if after.is_empty() {
                            rest.trim()
                        } else if let Some(idx_a) = rest.find(after) {
                            rest[..idx_a].trim()
                        } else {
                            continue;
                        };
                        bound_param = Some(extracted.to_string());
                        break;
                    }
                }
            }
        }

        return (bound_key, bound_param);
    }

    if let Some((key, cmd_raw)) = bind_lines.first() {
        bound_key = key.clone();
        let cmd = cmd_raw.trim();
        if preset.has_param {
            if preset.command.contains("{{PARAM}}") {
                let mut parts = preset.command.splitn(2, "{{PARAM}}");
                let before = parts.next().unwrap_or("");
                let after = parts.next().unwrap_or("");
                if cmd.to_lowercase().starts_with(&before.to_lowercase()) {
                    let rest = &cmd[before.len()..];
                    let val = if !after.is_empty() && rest.ends_with(after) {
                        rest[..rest.len() - after.len()].trim()
                    } else {
                        rest.trim()
                    };
                    bound_param = Some(val.to_string());
                }
            } else if cmd.to_lowercase().starts_with(&preset.command.to_lowercase()) {
                bound_param = Some(cmd[preset.command.len()..].trim().to_string());
            }
        }
    }

    (bound_key, bound_param)
}

fn get_template_tokens(preset: &CfgCmdPreset) -> HashSet<String> {
    let mut tokens = HashSet::new();
    if let Some(m) = &preset.bind_match_cmd {
        tokens.insert(m.to_lowercase());
    }
    for line in preset.command.lines() {
        if let Some(caps) = ALIAS_RE.captures(line.trim()) {
            if let Some(tok) = caps.get(1) {
                tokens.insert(tok.as_str().to_lowercase());
            }
        }
    }
    tokens
}

pub fn analyze_cfg_content(
    cfg_text: &str,
    all_presets: &[CfgCmdPreset],
    active_profile: CfgProfileId,
) -> CfgAnalysisResult {
    let lines: Vec<&str> = cfg_text.lines().collect();
    let (binds, all_bind_lines, duplicate_keys) = parse_all_binds(cfg_text);
    let preset_by_id: HashMap<&str, &CfgCmdPreset> =
        all_presets.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut by_preset_id: HashMap<String, InstalledCfgModule> = HashMap::new();
    let mut claimed_lines: HashSet<usize> = HashSet::new();

    // Pass 1: Explicit [99x:<id>] modular blocks
    let mut i = 0;
    while i < lines.len() {
        if let Some(start_caps) = BLOCK_START_RE.captures(lines[i]) {
            let preset_id = start_caps
                .get(1)
                .map(|m| m.as_str().trim())
                .unwrap_or("")
                .to_string();
            let mut end_idx = None;
            for (j, line) in lines.iter().enumerate().skip(i + 1) {
                if let Some(end_caps) = BLOCK_END_RE.captures(line) {
                    if end_caps.get(1).map(|m| m.as_str().trim()) == Some(preset_id.as_str()) {
                        end_idx = Some(j);
                        break;
                    }
                }
                if BLOCK_START_RE.is_match(line) {
                    break;
                }
            }
            if let Some(end) = end_idx {
                let block_lines = &lines[i..=end];
                let preset_opt = preset_by_id
                    .get(preset_id.as_str())
                    .map(|p| (*p).clone())
                    .or_else(|| {
                        if preset_id.starts_with(KAOMOJI_CUSTOM_PREFIX) {
                            build_custom_kaomoji_preset_from_block(&preset_id, block_lines)
                        } else {
                            None
                        }
                    });
                if let Some(preset) = preset_opt {
                    let (bound_key, bound_param) =
                        extract_module_meta_from_block(&preset, block_lines);
                    for k in i..=end {
                        claimed_lines.insert(k);
                    }
                    by_preset_id.insert(
                        preset.id.clone(),
                        InstalledCfgModule {
                            preset_id: preset.id.clone(),
                            preset,
                            start_line: i,
                            end_line: end,
                            is_marked: true,
                            bound_key,
                            bound_param,
                            raw_block: block_lines.join("\n"),
                        },
                    );
                    i = end + 1;
                    continue;
                }
            }
        }
        i += 1;
    }

    let active_profile_str = match active_profile {
        CfgProfileId::Fys => "fys",
        CfgProfileId::Exg => "exg",
    };

    let profile_presets: Vec<&CfgCmdPreset> = all_presets
        .iter()
        .filter(|p| {
            (p.profile == active_profile_str || p.profile == "common")
                && !by_preset_id.contains_key(&p.id)
        })
        .collect();

    // Pass 2A: Legacy key-template scripts
    for preset in &profile_presets {
        if !preset.is_key_template {
            continue;
        }
        let Some(match_cmd) = preset.bind_match_cmd.as_deref() else {
            continue;
        };
        let match_lower = match_cmd.to_lowercase();
        let Some(bind_line) = all_bind_lines.iter().find(|b| {
            !claimed_lines.contains(&b.line_index) && b.command.trim().to_lowercase() == match_lower
        }) else {
            continue;
        };

        let tokens = get_template_tokens(preset);
        let mut start = bind_line.line_index;
        let mut end = bind_line.line_index;

        let is_related = |idx: usize, claimed: &HashSet<usize>| -> bool {
            if idx >= lines.len() || claimed.contains(&idx) {
                return false;
            }
            let t = lines[idx].trim();
            if t.is_empty() || t.starts_with("//") {
                return false;
            }
            if let Some(caps) = ALIAS_RE.captures(t) {
                if let Some(tok) = caps.get(1) {
                    if tokens.contains(&tok.as_str().to_lowercase()) {
                        return true;
                    }
                }
            }
            if preset.param_is_key && UNATTACK_BIND_RE.is_match(t) {
                return true;
            }
            if t.to_lowercase().starts_with("cl_allow_multi_input_binds")
                && preset.command.contains("cl_allow_multi_input_binds")
            {
                return true;
            }
            false
        };

        while start > 0 && is_related(start - 1, &claimed_lines) {
            start -= 1;
        }
        while end + 1 < lines.len() && is_related(end + 1, &claimed_lines) {
            end += 1;
        }
        if start > 0
            && !claimed_lines.contains(&(start - 1))
            && lines[start - 1].trim().starts_with("//")
            && !BLOCK_END_RE.is_match(lines[start - 1])
        {
            start -= 1;
        }

        let block_lines = &lines[start..=end];
        let (bound_key, bound_param) = extract_module_meta_from_block(preset, block_lines);
        for k in start..=end {
            claimed_lines.insert(k);
        }
        by_preset_id.insert(
            preset.id.clone(),
            InstalledCfgModule {
                preset_id: preset.id.clone(),
                preset: (*preset).clone(),
                start_line: start,
                end_line: end,
                is_marked: false,
                bound_key: if bound_key.is_empty() {
                    bind_line.key.clone()
                } else {
                    bound_key
                },
                bound_param,
                raw_block: block_lines.join("\n"),
            },
        );
    }

    // Pass 2B: Legacy direct-cvar blocks
    let norm_line = |s: &str| -> String {
        s.trim()
            .to_lowercase()
            .replace('"', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };

    for preset in &profile_presets {
        if !preset.is_direct_cvar {
            continue;
        }
        let expected_lines: Vec<&str> = preset
            .command
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
            .collect();
        if expected_lines.is_empty() {
            continue;
        }

        if preset.has_param && preset.command.contains("{{PARAM}}") {
            let prefix = preset
                .command
                .split("{{PARAM}}")
                .next()
                .unwrap_or("")
                .trim()
                .to_lowercase();
            if let Some(idx) = lines.iter().enumerate().find_map(|(i, l)| {
                let t = l.trim();
                if !claimed_lines.contains(&i)
                    && !t.starts_with("//")
                    && t.to_lowercase().starts_with(&prefix)
                {
                    Some(i)
                } else {
                    None
                }
            }) {
                let mut start = idx;
                if start > 0
                    && !claimed_lines.contains(&(start - 1))
                    && lines[start - 1].trim().starts_with("//")
                    && !BLOCK_END_RE.is_match(lines[start - 1])
                {
                    start -= 1;
                }
                let block_lines = &lines[start..=idx];
                let (_, bound_param) = extract_module_meta_from_block(preset, block_lines);
                for k in start..=idx {
                    claimed_lines.insert(k);
                }
                by_preset_id.insert(
                    preset.id.clone(),
                    InstalledCfgModule {
                        preset_id: preset.id.clone(),
                        preset: (*preset).clone(),
                        start_line: start,
                        end_line: idx,
                        is_marked: false,
                        bound_key: String::new(),
                        bound_param,
                        raw_block: block_lines.join("\n"),
                    },
                );
            }
            continue;
        }

        let mut matched_indices = Vec::new();
        for exp in &expected_lines {
            let target = norm_line(exp);
            if let Some(found) = lines.iter().enumerate().find_map(|(idx, l)| {
                let t = l.trim();
                if !claimed_lines.contains(&idx)
                    && !matched_indices.contains(&idx)
                    && !t.starts_with("//")
                    && norm_line(t) == target
                {
                    Some(idx)
                } else {
                    None
                }
            }) {
                matched_indices.push(found);
            }
        }

        let threshold = if expected_lines.len() <= 2 {
            expected_lines.len()
        } else {
            (expected_lines.len() + 1) / 2
        };

        if matched_indices.len() >= threshold {
            matched_indices.sort_unstable();
            let mut start = matched_indices[0];
            let end = *matched_indices.last().unwrap();
            if end - start <= expected_lines.len() + 3 {
                if start > 0
                    && !claimed_lines.contains(&(start - 1))
                    && lines[start - 1].trim().starts_with("//")
                    && !BLOCK_END_RE.is_match(lines[start - 1])
                {
                    start -= 1;
                }
                for k in start..=end {
                    claimed_lines.insert(k);
                }
                let block_lines = &lines[start..=end];
                by_preset_id.insert(
                    preset.id.clone(),
                    InstalledCfgModule {
                        preset_id: preset.id.clone(),
                        preset: (*preset).clone(),
                        start_line: start,
                        end_line: end,
                        is_marked: false,
                        bound_key: String::new(),
                        bound_param: None,
                        raw_block: block_lines.join("\n"),
                    },
                );
            }
        }
    }

    // Pass 2C: Legacy single-line bind presets (longest command first)
    let mut single_bind_presets: Vec<&CfgCmdPreset> = profile_presets
        .iter()
        .copied()
        .filter(|p| !p.is_direct_cvar && !p.is_key_template)
        .collect();
    single_bind_presets.sort_by(|a, b| b.command.len().cmp(&a.command.len()));

    for preset in single_bind_presets {
        let cmd_lower = preset.command.trim().to_lowercase();
        let has_template_param = preset.command.contains("{{PARAM}}");
        let template_prefix = if has_template_param {
            preset
                .command
                .split("{{PARAM}}")
                .next()
                .unwrap_or("")
                .trim()
                .to_lowercase()
        } else {
            String::new()
        };

        let Some(matched) = all_bind_lines.iter().find(|b| {
            if claimed_lines.contains(&b.line_index) {
                return false;
            }
            let b_cmd = b.command.trim().to_lowercase();
            if has_template_param {
                b_cmd.starts_with(&template_prefix)
            } else if preset.has_param {
                b_cmd == cmd_lower || b_cmd.starts_with(&format!("{cmd_lower} "))
            } else {
                b_cmd == cmd_lower
            }
        }) else {
            continue;
        };

        let mut start = matched.line_index;
        let end = matched.line_index;
        if start > 0
            && !claimed_lines.contains(&(start - 1))
            && lines[start - 1].trim().starts_with("//")
            && !BLOCK_END_RE.is_match(lines[start - 1])
        {
            let prev_trim = lines[start - 1].trim();
            let prefix_chars: String = preset.label.chars().take(2).collect();
            if !prev_trim.starts_with("// ===") && !prefix_chars.is_empty() && prev_trim.contains(&prefix_chars) {
                start -= 1;
            }
        }

        let block_lines = &lines[start..=end];
        let (bound_key, bound_param) = extract_module_meta_from_block(preset, block_lines);
        for k in start..=end {
            claimed_lines.insert(k);
        }
        by_preset_id.insert(
            preset.id.clone(),
            InstalledCfgModule {
                preset_id: preset.id.clone(),
                preset: preset.clone(),
                start_line: start,
                end_line: end,
                is_marked: false,
                bound_key: if bound_key.is_empty() {
                    matched.key.clone()
                } else {
                    bound_key
                },
                bound_param,
                raw_block: block_lines.join("\n"),
            },
        );
    }

    let mut installed_list: Vec<InstalledCfgModule> = by_preset_id.values().cloned().collect();
    installed_list.sort_by_key(|m| m.start_line);

    let unmatched_binds: Vec<ParsedBind> = all_bind_lines
        .into_iter()
        .filter(|b| !claimed_lines.contains(&b.line_index))
        .collect();

    CfgAnalysisResult {
        binds,
        duplicate_keys,
        by_preset_id,
        installed_list,
        unmatched_binds,
    }
}

pub fn format_marked_module(preset: &CfgCmdPreset, body: &str, key_label: Option<&str>) -> String {
    let suffix = match key_label {
        Some(k) if !k.is_empty() => format!(" ({k})"),
        _ => String::new(),
    };
    format!(
        "// >>> [99x:{}] {}{}\n{}\n// <<< [99x:{}]",
        preset.id,
        preset.label,
        suffix,
        body.trim_end(),
        preset.id
    )
}

pub fn upsert_module_in_cfg(
    cfg_text: &str,
    preset: &CfgCmdPreset,
    body: &str,
    existing: Option<&InstalledCfgModule>,
    key_label: Option<&str>,
) -> String {
    let formatted = format_marked_module(preset, body, key_label);
    if let Some(mod_info) = existing {
        let lines: Vec<&str> = cfg_text.lines().collect();
        let mut out: Vec<String> = Vec::new();
        for l in lines.iter().take(mod_info.start_line) {
            out.push((*l).to_string());
        }
        for l in formatted.lines() {
            out.push(l.to_string());
        }
        for l in lines.iter().skip(mod_info.end_line + 1) {
            out.push((*l).to_string());
        }
        return out.join("\n");
    }
    let trimmed_end = cfg_text.trim_end();
    if trimmed_end.is_empty() {
        format!("{formatted}\n")
    } else {
        format!("{trimmed_end}\n\n{formatted}\n")
    }
}

pub fn remove_line_range_from_cfg(cfg_text: &str, start_line: usize, end_line: usize) -> String {
    let lines: Vec<&str> = cfg_text.lines().collect();
    let mut cleaned: Vec<&str> = Vec::new();
    let mut blank_run = 0usize;

    for (idx, line) in lines.iter().enumerate() {
        if idx >= start_line && idx <= end_line {
            continue;
        }
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run <= 1 {
                cleaned.push(*line);
            }
        } else {
            blank_run = 0;
            cleaned.push(*line);
        }
    }

    let joined = cleaned.join("\n");
    let trimmed_start = joined.trim_start_matches('\n');
    if trimmed_start.is_empty() {
        String::new()
    } else {
        format!("{}\n", trimmed_start.trim_end_matches('\n'))
    }
}
