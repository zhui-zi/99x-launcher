#![allow(dead_code)]

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CommunityId {
    #[default]
    Exg,
    Zed,
    Fys,
}

impl CommunityId {
    pub const ALL: [CommunityId; 3] = [CommunityId::Exg, CommunityId::Zed, CommunityId::Fys];

    pub fn as_str(&self) -> &'static str {
        match self {
            CommunityId::Exg => "exg",
            CommunityId::Zed => "zed",
            CommunityId::Fys => "fys",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            CommunityId::Exg => "EXG",
            CommunityId::Zed => "ZED",
            CommunityId::Fys => "FYS",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            CommunityId::Exg => "EXG 社区",
            CommunityId::Zed => "ZED 僵尸乐园",
            CommunityId::Fys => "FYS 风云社",
        }
    }

    pub fn portal_info(&self) -> (&'static str, &'static str) {
        match self {
            CommunityId::Exg => ("EXG 社区官网", "https://darkrp.cn/servers"),
            CommunityId::Zed => ("ZED 僵尸乐园", "https://s.zombieden.cn/"),
            CommunityId::Fys => ("FYS 风云社", "https://fyscs.cn/"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ServerCommunity {
    #[default]
    Exg,
    Zed,
    Fys,
    Custom,
}

impl From<CommunityId> for ServerCommunity {
    fn from(c: CommunityId) -> Self {
        match c {
            CommunityId::Exg => ServerCommunity::Exg,
            CommunityId::Zed => ServerCommunity::Zed,
            CommunityId::Fys => ServerCommunity::Fys,
        }
    }
}

impl ServerCommunity {
    pub fn matches_tab(&self, tab: CommunityId) -> bool {
        match self {
            ServerCommunity::Custom => true,
            ServerCommunity::Exg => tab == CommunityId::Exg,
            ServerCommunity::Zed => tab == CommunityId::Zed,
            ServerCommunity::Fys => tab == CommunityId::Fys,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ServerCommunity::Exg => "EXG 社区",
            ServerCommunity::Zed => "ZED 僵尸乐园",
            ServerCommunity::Fys => "FYS 风云社",
            ServerCommunity::Custom => "全社区可见",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn cycle(self) -> Self {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "跟随系统",
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    Default,
    #[default]
    PlayersDesc,
    PlayersAsc,
    PingAsc,
    Difficulty,
}

impl SortMode {
    pub const ALL: [SortMode; 5] = [
        SortMode::PlayersDesc,
        SortMode::PlayersAsc,
        SortMode::PingAsc,
        SortMode::Difficulty,
        SortMode::Default,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortMode::PlayersDesc => "人数从多到少",
            SortMode::PlayersAsc => "人数从少到多",
            SortMode::PingAsc => "延迟从低到高",
            SortMode::Difficulty => "地图难度优先",
            SortMode::Default => "社区默认排序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Card,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LaunchMode {
    SteamConnect,
    #[default]
    SteamRungameid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RegionFlag {
    #[default]
    Worldwide,
    Perfectworld,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CloseBehavior {
    #[default]
    Tray,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum DifficultyLevel {
    #[serde(rename = "简单")]
    Easy,
    #[serde(rename = "普通")]
    Normal,
    #[serde(rename = "困难")]
    Hard,
    #[serde(rename = "极难")]
    Extreme,
    #[serde(rename = "梦魇")]
    Nightmare,
    #[serde(rename = "史诗")]
    Epic,
    #[serde(rename = "未知")]
    #[default]
    Unknown,
}

impl DifficultyLevel {
    pub const ALL: [DifficultyLevel; 7] = [
        DifficultyLevel::Easy,
        DifficultyLevel::Normal,
        DifficultyLevel::Hard,
        DifficultyLevel::Extreme,
        DifficultyLevel::Nightmare,
        DifficultyLevel::Epic,
        DifficultyLevel::Unknown,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DifficultyLevel::Easy => "简单",
            DifficultyLevel::Normal => "普通",
            DifficultyLevel::Hard => "困难",
            DifficultyLevel::Extreme => "极难",
            DifficultyLevel::Nightmare => "梦魇",
            DifficultyLevel::Epic => "史诗",
            DifficultyLevel::Unknown => "未知",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            DifficultyLevel::Unknown => 0,
            DifficultyLevel::Easy => 1,
            DifficultyLevel::Normal => 2,
            DifficultyLevel::Hard => 3,
            DifficultyLevel::Extreme => 4,
            DifficultyLevel::Nightmare => 5,
            DifficultyLevel::Epic => 6,
        }
    }

    pub fn from_str_label(raw: &str) -> Self {
        match raw.trim() {
            "简单" => DifficultyLevel::Easy,
            "普通" => DifficultyLevel::Normal,
            "困难" => DifficultyLevel::Hard,
            "极难" => DifficultyLevel::Extreme,
            "梦魇" => DifficultyLevel::Nightmare,
            "史诗" => DifficultyLevel::Epic,
            _ => DifficultyLevel::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomServerConfig {
    pub id: String,
    pub community: ServerCommunity,
    pub name: String,
    pub ip: String,
    pub port: u16,
    #[serde(default = "default_custom_group")]
    pub group: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub created_at: String,
}

fn default_custom_group() -> String {
    "自定义服务器".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MapPlayRecord {
    pub map: String,
    #[serde(default)]
    pub map_display_name: String,
    #[serde(default = "default_unknown_diff")]
    pub difficulty: String,
    #[serde(default)]
    pub play_count: u32,
    #[serde(default)]
    pub round_count: u32,
    #[serde(default)]
    pub total_minutes: f64,
    #[serde(default)]
    pub last_played_at: String,
    #[serde(default)]
    pub last_server_name: String,
}

fn default_unknown_diff() -> String {
    "未知".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySessionLog {
    pub id: String,
    pub server_id: String,
    pub server_name: String,
    pub community: ServerCommunity,
    pub map: String,
    #[serde(default)]
    pub map_display_name: String,
    #[serde(default = "default_unknown_diff")]
    pub difficulty: String,
    pub joined_at: String,
    #[serde(default)]
    pub ended_at: Option<String>,
    #[serde(default)]
    pub duration_minutes: f64,
    #[serde(default)]
    pub rounds_played: u32,
    #[serde(default)]
    pub source: Option<String>, // "gsi" | "a2s_track" | "launch"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GsiLiveState {
    pub connected: bool,
    pub config_installed: bool,
    pub config_path: String,
    pub in_game: bool,
    pub map: String,
    pub map_phase: String,
    pub round_number: i32,
    pub round_phase: String,
    #[serde(default)]
    pub player_activity: String,
    pub last_event_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GsiEventType {
    MapStart,
    RoundIncrement,
    Heartbeat,
    MapEnd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GsiPlayEvent {
    #[serde(rename = "type")]
    pub event_type: GsiEventType,
    pub map: String,
    pub map_phase: String,
    pub round_number: i32,
    pub round_phase: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerHistoryPoint {
    pub timestamp: i64,
    pub players: u32,
    pub max_players: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherSettings {
    pub theme: ThemeMode,
    pub active_community: CommunityId,
    pub auto_refresh_interval_sec: u32,
    pub sort_by: SortMode,
    pub sort_in_group: bool,
    pub view_mode: ViewMode,
    pub cs2_path: String,
    pub steam_path: String,
    pub launch_mode: LaunchMode,
    pub region_flag: RegionFlag,
    pub extra_launch_args: String,
    pub sound_volume: f32,
    pub sound_enabled: bool,
    pub desktop_notification: bool,
    pub map_watch_notify_sound: bool,
    pub close_behavior: CloseBehavior,
    pub minimize_to_tray: bool,
    pub auto_join_default_threshold_offset: u32,
    pub auto_join_poll_delay_ms: u32,
    pub auto_join_concurrency: u32,
    pub auto_join_verify_timeout_sec: u32,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            active_community: CommunityId::Exg,
            auto_refresh_interval_sec: 3,
            sort_by: SortMode::PlayersDesc,
            sort_in_group: true,
            view_mode: ViewMode::Card,
            cs2_path: String::new(),
            steam_path: String::new(),
            launch_mode: LaunchMode::SteamRungameid,
            region_flag: RegionFlag::Worldwide,
            extra_launch_args: String::new(),
            sound_volume: 0.85,
            sound_enabled: true,
            desktop_notification: true,
            map_watch_notify_sound: true,
            close_behavior: CloseBehavior::Tray,
            minimize_to_tray: false,
            auto_join_default_threshold_offset: 1,
            auto_join_poll_delay_ms: 500,
            auto_join_concurrency: 1,
            auto_join_verify_timeout_sec: 15,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedData {
    pub custom_servers: Vec<CustomServerConfig>,
    pub favorites: Vec<String>,
    pub watched_server_ids: Vec<String>,
    pub watched_map_keywords: Vec<String>,
    pub map_play_stats: HashMap<String, MapPlayRecord>,
    pub play_sessions: Vec<PlaySessionLog>,
    pub server_history: HashMap<String, Vec<ServerHistoryPoint>>,
    pub settings: LauncherSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedCommunityServer {
    pub id: String,
    pub community: CommunityId,
    pub group: String,
    pub group_order: i32,
    pub sort: i32,
    pub display_name: String,
    pub full_title: String,
    pub ip: String,
    pub port: u16,
    pub region: String,
    pub online: bool,
    pub players: u32,
    pub max_players: u32,
    pub bots: u32,
    pub map: String,
    pub map_display_name: String,
    pub map_difficulty: String,
    pub map_workshop_id: u64,
    pub ping: i32,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ServerItem {
    pub id: String,
    pub community: ServerCommunity,
    pub is_custom: bool,
    pub group: String,
    pub group_order: i32,
    pub sort: i32,
    pub display_name: String,
    pub full_title: String,
    pub ip: String,
    pub port: u16,
    pub address: String,
    pub region: String,
    pub online: bool,
    pub players: u32,
    pub max_players: u32,
    pub bots: u32,
    pub map: String,
    pub map_display_name: String,
    pub map_difficulty: DifficultyLevel,
    pub map_workshop_id: u64,
    pub ping: i32,
    pub vac: Option<bool>,
    pub keywords: String,
    pub notes: String,
}

#[derive(Debug, Clone)]
pub struct MapChangeEvent {
    pub id: String,
    pub time: String,
    pub server_id: String,
    pub server_name: String,
    pub community: ServerCommunity,
    pub old_map: String,
    pub new_map: String,
    pub new_map_display_name: String,
    pub difficulty: DifficultyLevel,
    pub is_keyword_match: bool,
    pub matched_keyword: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExgOnlineStatPoint {
    pub timestamp: i64,
    pub total_players: u32,
    #[serde(default)]
    pub online_servers: u32,
}

#[derive(Debug, Clone, Default)]
pub struct A2SInfoResult {
    pub online: bool,
    pub ip: String,
    pub port: u16,
    pub ping: i32,
    pub name: Option<String>,
    pub map: Option<String>,
    pub folder: Option<String>,
    pub game: Option<String>,
    pub app_id: Option<u16>,
    pub players: Option<u32>,
    pub max_players: Option<u32>,
    pub bots: Option<u32>,
    pub vac: Option<bool>,
    pub password: Option<bool>,
    pub version: Option<String>,
    pub keywords: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct A2SPlayer {
    pub index: u8,
    pub name: String,
    pub score: i32,
    pub duration: u32,
}

#[derive(Debug, Clone)]
pub struct A2SPlayersResult {
    pub online: bool,
    pub players: Vec<A2SPlayer>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AutoJoinOptions {
    pub server_id: String,
    pub server_name: String,
    pub ip: String,
    pub port: u16,
    pub target_max_players: u32,
    pub poll_delay_ms: u32,
    pub concurrency: u32,
    pub verify_timeout_sec: u32,
}

#[derive(Debug, Clone)]
pub struct AutoJoinTask {
    pub server: ServerItem,
    pub target_max_players: u32,
    pub poll_delay_ms: u32,
    pub concurrency: u32,
    pub attempts: u32,
    pub current_players: i32,
    pub max_players: i32,
    pub ping: i32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyStatus {
    Verifying,
    AwaitingConfirm,
}

#[derive(Debug, Clone)]
pub struct AutoJoinVerifyingState {
    pub server_id: String,
    pub server_name: String,
    pub ip: String,
    pub port: u16,
    pub target_map: String,
    pub join_attempt_no: u32,
    pub gsi_connected: bool,
    pub remaining_sec: u32,
    pub total_sec: u32,
    pub status: VerifyStatus,
    pub current_players: i32,
    pub max_players: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Info,
    Success,
    Warn,
}

#[derive(Debug, Clone)]
pub struct AutoJoinLogEntry {
    pub time: String,
    pub text: String,
    pub kind: LogKind,
}

#[derive(Debug, Clone, Default)]
pub struct AutoJoinState {
    pub tasks: HashMap<String, AutoJoinTask>,
    pub verifying: Option<AutoJoinVerifyingState>,
    pub logs: Vec<AutoJoinLogEntry>,
}

#[derive(Debug, Clone)]
pub struct MapFileEntry {
    pub id: String,
    pub name: String,
    pub is_workshop: bool,
    pub workshop_id: Option<String>,
    pub file_path: String,
    pub size_bytes: u64,
    pub mtime_ms: i64,
    pub file_count: u32,
}

#[derive(Debug, Clone, Default)]
pub struct MapScanResult {
    pub workshop_dir: String,
    pub local_maps_dir: String,
    pub total_size_bytes: u64,
    pub entries: Vec<MapFileEntry>,
}

#[derive(Debug, Clone)]
pub struct CfgFileInfo {
    pub name: String,
    pub file_path: String,
    pub size_bytes: u64,
    pub mtime_ms: i64,
}

#[derive(Debug, Clone)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub download_url: String,
    pub release_notes: String,
    pub published_at: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapDictValue {
    #[serde(rename = "mapNameCN", alias = "mapNameCn", default)]
    pub map_name_cn: String,
    #[serde(default)]
    pub difficulty: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CfgProfileId {
    Fys,
    Exg,
}

impl CfgProfileId {
    pub fn from_community(community: CommunityId) -> Self {
        match community {
            CommunityId::Fys => CfgProfileId::Fys,
            _ => CfgProfileId::Exg,
        }
    }

    pub fn categories(self) -> &'static [&'static str] {
        match self {
            CfgProfileId::Fys => &[
                "ZE 买枪与道具",
                "ZE 核心与指挥",
                "玩家通用指令",
                "全模式专有",
                "游戏优化与操作",
                "颜文字表情",
            ],
            CfgProfileId::Exg => &[
                "EXG 基本与订图",
                "EXG ZE / ZM 与指挥",
                "EXG 快捷买枪与道具",
                "EXG 进阶视角与脚本",
                "游戏优化与操作",
                "颜文字表情",
            ],
        }
    }

    pub fn reference_url(self) -> &'static str {
        match self {
            CfgProfileId::Fys => "https://bbs.fyscs.cn/t-162844-1.html",
            CfgProfileId::Exg => "https://bbs.darkrp.cn/forum-post/6143.html/",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CfgCmdPreset {
    pub id: String,
    pub profile: String, // "fys" | "exg" | "common"
    pub category: String,
    #[serde(default)]
    pub sub_group: Option<String>,
    pub label: String,
    pub cmd_display: String,
    pub desc: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub default_key: String,
    pub command: String,
    #[serde(default)]
    pub is_direct_cvar: bool,
    #[serde(default)]
    pub is_key_template: bool,
    #[serde(default)]
    pub bind_match_cmd: Option<String>,
    #[serde(default)]
    pub has_param: bool,
    #[serde(default)]
    pub param_label: Option<String>,
    #[serde(default)]
    pub param_placeholder: Option<String>,
    #[serde(default)]
    pub default_param: Option<String>,
    #[serde(default)]
    pub param_required: bool,
    #[serde(default)]
    pub param_is_key: bool,
}
