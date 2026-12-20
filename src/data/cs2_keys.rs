#![allow(dead_code)]
use std::collections::HashMap;

pub fn normalize_cs2_key_token(raw: &str) -> String {
    let k = raw.trim().to_lowercase();
    if k == "semicolon" {
        return ";".to_string();
    }
    if k == "mouse_x" || k == "mouse_y" {
        return String::new();
    }
    k
}

pub fn default_cs2_binds() -> HashMap<String, String> {
    let pairs = [
        ("w", "+forward"),
        ("s", "+back"),
        ("a", "+left"),
        ("d", "+right"),
        ("space", "+jump"),
        ("ctrl", "+duck"),
        ("shift", "+sprint"),
        ("e", "+use"),
        ("r", "+reload"),
        ("q", "lastinv"),
        ("g", "drop"),
        ("b", "buymenu"),
        ("f", "+lookatweapon"),
        ("t", "+spray_menu"),
        ("y", "messagemode"),
        ("u", "messagemode2"),
        ("k", "+voicerecord"),
        ("m", "teammenu"),
        ("tab", "+showscores"),
        ("`", "toggleconsole"),
        ("1", "slot1"),
        ("2", "slot2"),
        ("3", "slot3"),
        ("4", "slot4"),
        ("5", "slot5"),
        ("6", "slot6"),
        ("7", "slot7"),
        ("8", "slot8"),
        ("9", "slot9"),
        ("0", "slot10"),
        ("z", "radio"),
        ("x", "slot12"),
        ("c", "radio2"),
        ("f3", "autobuy"),
        ("f4", "rebuy"),
        ("mouse1", "+attack"),
        ("mouse2", "+attack2"),
        ("mouse3", "player_ping"),
        ("mwheelup", "invprev"),
        ("mwheeldown", "invnext"),
    ];
    pairs
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

pub fn build_effective_cs2_binds(
    user_overrides: &HashMap<String, String>,
) -> HashMap<String, String> {
    let mut merged = default_cs2_binds();
    for (raw_key, raw_cmd) in user_overrides {
        let key = normalize_cs2_key_token(raw_key);
        if key.is_empty() {
            continue;
        }
        let cmd = raw_cmd.trim();
        if cmd.is_empty() || cmd.eq_ignore_ascii_case("<unbound>") {
            merged.remove(&key);
        } else {
            merged.insert(key, cmd.to_string());
        }
    }
    merged
}

pub fn format_cs2_command_label(cmd: &str) -> String {
    let clean = cmd.trim();
    let lower = clean.to_lowercase();
    let label = match lower.as_str() {
        "+forward" => Some("前进"),
        "+back" => Some("后退"),
        "+left" => Some("向左移动"),
        "+right" => Some("向右移动"),
        "+jump" => Some("跳跃"),
        "+duck" => Some("蹲下"),
        "+sprint" => Some("静步"),
        "+use" => Some("使用/互动"),
        "+reload" => Some("换弹"),
        "lastinv" => Some("切回上一武器"),
        "drop" => Some("丢弃武器"),
        "buymenu" => Some("购买菜单"),
        "+lookatweapon" => Some("检视武器"),
        "+spray_menu" => Some("涂鸦菜单"),
        "messagemode" => Some("全局聊天"),
        "messagemode2" => Some("队内聊天"),
        "+voicerecord" => Some("语音麦克风"),
        "teammenu" => Some("选择阵营"),
        "+showscores" => Some("计分板"),
        "toggleconsole" => Some("控制台"),
        "slot1" => Some("主武器"),
        "slot2" => Some("副武器"),
        "slot3" => Some("近战武器"),
        "slot4" => Some("投掷物循环"),
        "slot5" => Some("C4 / 炸弹"),
        "slot6" => Some("高爆手雷"),
        "slot7" => Some("闪光弹"),
        "slot8" => Some("烟雾弹"),
        "slot9" => Some("诱饵弹"),
        "slot10" => Some("燃烧弹"),
        "slot12" => Some("医疗针"),
        "radio" => Some("无线电"),
        "radio1" => Some("无线电1"),
        "radio2" => Some("无线电2"),
        "radio3" => Some("无线电3"),
        "autobuy" => Some("自动购买"),
        "rebuy" => Some("重复购买"),
        "+attack" => Some("开火"),
        "+attack2" => Some("副攻击/开镜"),
        "player_ping" => Some("标记点"),
        "invprev" => Some("上一武器"),
        "invnext" => Some("下一武器"),
        "+radialradio" => Some("轮盘指令1"),
        "+radialradio2" => Some("轮盘指令2"),
        "+radialradio3" => Some("轮盘指令3"),
        _ => None,
    };
    match label {
        Some(cn) => format!("{cn} ({clean})"),
        None => clean.to_string(),
    }
}
