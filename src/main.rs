#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod data;
mod models;
mod services;
mod ui;

use gpui_kit::{AppContext as _, Bounds, TaskExt as _, WindowBounds, WindowOptions, px, size};
use gpui_kit::component::TitleBar;

static APP_ICON_ICO: &[u8] = include_bytes!("../assets/icon.ico");

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\99xLauncherSingleInstanceMutex\0"
        .encode_utf16()
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            windows_sys::Win32::Foundation::CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

#[cfg(windows)]
fn focus_existing_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    let title: Vec<u16> = "99x launcher\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
    }
}

fn main() {
    #[cfg(windows)]
    let _single_instance = match acquire_single_instance() {
        Some(g) => g,
        None => {
            focus_existing_window();
            return;
        }
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            ui::theme::init_app_theme(cx);

            let bounds = Bounds::centered(None, size(px(1360.), px(860.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1040.), px(680.))),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                window.set_window_title("99x launcher");
                cx.new(|cx| ui::LauncherApp::new(window, cx, APP_ICON_ICO))
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use crate::data::cfg_modules::{
        KaomojiChatChannel, analyze_cfg_content, create_custom_kaomoji_preset,
        remove_line_range_from_cfg, sanitize_cs2_say_text, upsert_module_in_cfg,
    };
    use crate::data::map_resolver::{
        build_map_lookup_index, normalize_map_base_name, resolve_map_meta,
    };
    use crate::data::{CFG_PRESETS, MAP_FALLBACK_DICT};
    use crate::models::{
        CfgProfileId, DifficultyLevel, LaunchMode, PersistedData, RegionFlag, ServerCommunity,
    };
    use crate::services::game::{build_connect_url, effective_launch_mode};
    use crate::ui::add_server_modal::parse_server_address;

    #[test]
    fn embedded_assets_load_completely() {
        assert_eq!(CFG_PRESETS.len(), 246);
        assert_eq!(MAP_FALLBACK_DICT.len(), 161);
    }

    #[test]
    fn map_base_normalization_and_lookup() {
        assert_eq!(normalize_map_base_name("ze_2012_p_v1fix"), "ze_2012");
        let idx = build_map_lookup_index(&HashMap::new(), &[]);
        let (cn, diff) = resolve_map_meta("ze_2012_p", None, None, &idx);
        assert_eq!(cn, "2012世界末日");
        assert_eq!(diff, DifficultyLevel::Normal);

        let (lobby_cn, lobby_diff) = resolve_map_meta("fys_lobby_v2", None, None, &idx);
        assert_eq!(lobby_cn, "风云社大厅");
        assert_eq!(lobby_diff, DifficultyLevel::Easy);
    }

    #[test]
    fn cfg_modular_upsert_analyze_and_remove() {
        let preset = CFG_PRESETS
            .iter()
            .find(|p| p.id == "exg_hide")
            .expect("exg_hide preset exists");
        let cfg = upsert_module_in_cfg("", preset, r#"bind "h" "say !hide""#, None, Some("h"));
        let analysis = analyze_cfg_content(&cfg, &CFG_PRESETS, CfgProfileId::Exg);
        let inst = analysis
            .by_preset_id
            .get("exg_hide")
            .expect("exg_hide detected");
        assert_eq!(inst.bound_key, "h");

        let removed = remove_line_range_from_cfg(&cfg, inst.start_line, inst.end_line);
        let analysis2 = analyze_cfg_content(&removed, &CFG_PRESETS, CfgProfileId::Exg);
        assert!(!analysis2.by_preset_id.contains_key("exg_hide"));
    }

    #[test]
    fn custom_kaomoji_sanitization_and_roundtrip() {
        let (text, sanitized) = sanitize_cs2_say_text(" (\"hello\"; world) \n");
        assert!(sanitized);
        assert_eq!(text, "('hello'； world)");
        let preset = create_custom_kaomoji_preset(&text, KaomojiChatChannel::SayTeam, None);
        let cfg = upsert_module_in_cfg(
            "",
            &preset,
            &format!("bind \"k\" \"{}\"", preset.command),
            None,
            Some("k"),
        );
        let analysis = analyze_cfg_content(&cfg, &CFG_PRESETS, CfgProfileId::Exg);
        assert_eq!(analysis.installed_list.len(), 1);
        assert_eq!(analysis.installed_list[0].bound_key, "k");
    }

    #[test]
    fn server_address_parser_handles_variants() {
        assert_eq!(
            parse_server_address("connect 202.189.4.124:27001"),
            Some(("202.189.4.124".to_string(), 27001))
        );
        assert_eq!(
            parse_server_address("steam://connect/1.2.3.4:27015/"),
            Some(("1.2.3.4".to_string(), 27015))
        );
        assert_eq!(
            parse_server_address("1.2.3.4"),
            Some(("1.2.3.4".to_string(), 27015))
        );
        assert_eq!(parse_server_address(""), None);
    }

    #[test]
    fn persisted_data_json_compat() {
        let legacy_json = r#"{
            "customServers": [],
            "favorites": ["exg_cs2ze1"],
            "watchedServerIds": ["exg_cs2ze1"],
            "watchedMapKeywords": ["ffxiv"],
            "mapPlayStats": {},
            "playSessions": [],
            "serverHistory": {},
            "settings": {
                "theme": "dark",
                "activeCommunity": "zed",
                "autoRefreshIntervalSec": 5,
                "sortBy": "ping_asc",
                "sortInGroup": false,
                "viewMode": "table",
                "launchMode": "steam_rungameid",
                "regionFlag": "perfectworld",
                "closeBehavior": "exit"
            }
        }"#;
        let parsed: PersistedData = serde_json::from_str(legacy_json).expect("valid legacy json");
        assert_eq!(parsed.favorites, vec!["exg_cs2ze1"]);
        assert_eq!(parsed.watched_map_keywords, vec!["ffxiv"]);
        assert_eq!(parsed.settings.auto_refresh_interval_sec, 5);
    }

    #[test]
    fn zed_connect_url_uses_rungameid_730() {
        assert_eq!(
            effective_launch_mode(LaunchMode::SteamConnect, ServerCommunity::Zed),
            LaunchMode::SteamRungameid
        );
        assert_eq!(
            effective_launch_mode(LaunchMode::SteamConnect, ServerCommunity::Exg),
            LaunchMode::SteamConnect
        );
        assert_eq!(
            build_connect_url(
                "110.42.9.22",
                27015,
                LaunchMode::SteamRungameid,
                RegionFlag::Worldwide,
                "-novid",
                true
            ),
            "steam://rungameid/730//+connect%20110.42.9.22:27015"
        );
        assert_eq!(
            build_connect_url(
                "110.42.9.22",
                27015,
                LaunchMode::SteamRungameid,
                RegionFlag::Worldwide,
                "-novid",
                false
            ),
            "steam://rungameid/730//-worldwide%20-novid%20+connect%20110.42.9.22:27015"
        );
    }
}
