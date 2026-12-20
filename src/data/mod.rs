pub mod cfg_modules;
pub mod cs2_keys;
pub mod grouping;
pub mod map_resolver;

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::models::{CfgCmdPreset, MapDictValue};

static CFG_PRESETS_JSON: &str = include_str!("../../assets/cfg_presets.json");
static MAP_FALLBACK_DICT_JSON: &str = include_str!("../../assets/map_fallback_dict.json");

pub static CFG_PRESETS: LazyLock<Vec<CfgCmdPreset>> = LazyLock::new(|| {
    serde_json::from_str(CFG_PRESETS_JSON).expect("embedded cfg_presets.json must be valid")
});

pub static MAP_FALLBACK_DICT: LazyLock<HashMap<String, MapDictValue>> = LazyLock::new(|| {
    serde_json::from_str(MAP_FALLBACK_DICT_JSON)
        .expect("embedded map_fallback_dict.json must be valid")
});

#[allow(dead_code)]
pub const FYS_BUNDLE_IDS: &[&str] = &[
    "fys_hide",
    "fys_ztele",
    "fys_tp",
    "fys_stopsound",
    "fys_sm",
    "fys_su",
    "fys_ehud",
    "fys_h",
    "fys_k",
    "fys_if",
    "fys_nade",
    "fys_ices",
    "fys_fire",
    "fys_push",
    "fys_hole",
    "fys_rebuy",
    "fys_bizon",
    "fys_p90",
    "fys_negev",
    "fys_m4a1",
    "fys_ak47",
    "common_mwheel",
    "common_voice",
    "common_fps",
];

#[allow(dead_code)]
pub const EXG_BUNDLE_IDS: &[&str] = &[
    "exg_multi_input",
    "exg_hide",
    "exg_ztele",
    "exg_qs",
    "exg_jy",
    "exg_hud",
    "exg_nv",
    "exg_tp",
    "exg_rtv",
    "exg_nomlist",
    "exg_xz",
    "exg_fdy",
    "exg_mm",
    "exg_he",
    "exg_dec",
    "exg_smoke",
    "exg_bizon",
    "exg_p90",
    "exg_negev",
    "exg_m4s",
    "exg_ak",
    "exg_ysylj",
    "exg_shake_stop",
    "exg_console_clean",
    "common_mwheel",
    "common_voice",
    "common_fps",
];
