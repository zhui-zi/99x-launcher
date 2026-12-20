pub mod add_server_modal;
pub mod analytics_view;
pub mod auto_join_bar;
pub mod cfg_manager_view;
pub mod map_cleaner_view;
pub mod map_monitor_view;
pub mod nav_rail;
pub mod server_drawer;
pub mod servers_view;
pub mod settings_view;
pub mod theme;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::{Local, Utc};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, InputState},
    status_bar::StatusBar,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    AppContext as _, ClipboardItem, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, WindowControlArea, div,
    prelude::FluentBuilder as _, px,
};

use crate::data::grouping::format_bytes;
use crate::data::map_resolver::{MapLookupIndex, build_map_lookup_index, resolve_map_meta};
use crate::models::{
    A2SInfoResult, AutoJoinLogEntry, AutoJoinOptions, AutoJoinState, AutoJoinTask, CloseBehavior,
    CommunityId, ExgOnlineStatPoint, GsiEventType, GsiLiveState, GsiPlayEvent, LogKind,
    MapChangeEvent, MapDictValue, MapPlayRecord, NormalizedCommunityServer, PersistedData,
    PlaySessionLog, ServerCommunity, ServerHistoryPoint, ServerItem, ThemeMode,
    UpdateCheckResult,
};
use crate::services::auto_join::{AutoJoinEvent, ResumeReason};
use crate::services::tray::{SystemTray, TrayAction};
use crate::services::{Backend, BackendEvent, game, notify, sound, storage, updater};
use crate::ui::add_server_modal::{AddServerModalState, render_add_server_modal};
use crate::ui::analytics_view::{AnalyticsViewState, render_analytics_view};
use crate::ui::auto_join_bar::render_auto_join_bar;
use crate::ui::cfg_manager_view::{CfgManagerState, render_cfg_manager_view};
use crate::ui::map_cleaner_view::{MapCleanerState, render_map_cleaner_view};
use crate::ui::map_monitor_view::render_map_monitor_view;
use crate::ui::nav_rail::NavTab;
use crate::ui::server_drawer::{ServerDrawerState, render_server_inspector};
use crate::ui::servers_view::{ServersViewState, render_servers_view};
use crate::ui::settings_view::render_settings_view;
use crate::ui::theme::{apply_theme_mode, status_dot};

#[allow(dead_code)]
struct ActivePlaySession {
    session_id: String,
    map_key: String,
    server_id: String,
    server_name: String,
    community: ServerCommunity,
    started_at_ms: i64,
    last_flushed_at_ms: i64,
    rounds_played: u32,
    source: String,
}

struct LastJoinedServer {
    server_id: String,
    server_name: String,
    community: ServerCommunity,
}

pub struct LauncherApp {
    pub backend: Backend,
    pub data: PersistedData,
    pub active_tab: NavTab,

    pub community_cache: HashMap<CommunityId, Vec<NormalizedCommunityServer>>,
    pub a2s_cache: HashMap<String, A2SInfoResult>,
    pub map_dict: HashMap<String, MapDictValue>,
    pub online_stats: Vec<ExgOnlineStatPoint>,
    pub map_lookup_index: MapLookupIndex,

    pub is_refreshing: bool,
    pub fetch_seq: u64,
    pub countdown_sec: u32,
    pub last_tick_1s: Instant,
    pub cs2_running: bool,

    pub gsi_state: GsiLiveState,
    pub auto_join: AutoJoinState,
    pub auto_join_expanded: bool,
    pub map_change_events: Vec<MapChangeEvent>,
    pub prev_maps: HashMap<String, String>,
    pub last_history_sample_ms: i64,

    active_play: Option<ActivePlaySession>,
    last_joined_server: Option<LastJoinedServer>,

    pub servers_view_state: ServersViewState,
    pub drawer_state: ServerDrawerState,
    pub add_modal_state: AddServerModalState,
    pub cleaner_state: MapCleanerState,
    #[allow(dead_code)]
    pub analytics_state: AnalyticsViewState,
    pub cfg_state: CfgManagerState,
    pub settings_status_msg: Option<String>,

    pub update_info: Option<UpdateCheckResult>,
    pub checking_update: bool,
    pub update_banner_dismissed: bool,

    pub toast: Option<(String, Instant)>,
    _tray: Option<SystemTray>,
    hwnd_raw: isize,
    is_quitting: Arc<AtomicBool>,

    // Persistent GPUI Kit Input Entities
    pub search_input: Entity<InputState>,
    pub monitor_kw_input: Entity<InputState>,
    pub cleaner_search_input: Entity<InputState>,
    pub cs2_path_input: Entity<InputState>,
    pub steam_path_input: Entity<InputState>,
    pub extra_launch_args_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl LauncherApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, ico_bytes: &[u8]) -> Self {
        let data = storage::load_persisted_data();
        let backend = Backend::new();
        let tray = SystemTray::create(ico_bytes);

        let initial_comm = data.settings.active_community;
        let initial_refresh = data.settings.auto_refresh_interval_sec.max(1);
        let needs_path_detect =
            data.settings.cs2_path.is_empty() || data.settings.steam_path.is_empty();
        let cs2_path_init = data.settings.cs2_path.clone();
        let steam_path_init = data.settings.steam_path.clone();
        let extra_args_init = data.settings.extra_launch_args.clone();

        backend.startup_preload();
        backend.check_update(true);
        if needs_path_detect {
            backend.detect_paths_async();
        } else {
            backend.ensure_gsi_config(cs2_path_init.clone(), true);
        }

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("搜索服务器、地图名、中文译名或 IP...")
        });
        let monitor_kw_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("输入地图关键词（中英文均可，如 ffxii / 魔戒）")
        });
        let cleaner_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("筛选地图文件名或创意工坊标题...")
        });
        let cs2_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("例如 C:\\Program Files (x86)\\Steam\\steamapps\\common\\Counter-Strike Global Offensive")
                .default_value(cs2_path_init)
        });
        let steam_path_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("例如 C:\\Program Files (x86)\\Steam")
                .default_value(steam_path_init)
        });
        let extra_launch_args_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("例如 -novid -console（留空即可）")
                .default_value(extra_args_init)
        });

        let add_modal_state = AddServerModalState::new(window, cx);
        let cfg_state = CfgManagerState::new(initial_comm, window, cx);

        let mut subscriptions = Vec::new();
        // Trigger re-render when search inputs change
        for inp in [
            &search_input,
            &cleaner_search_input,
            &cfg_state.preset_search_input,
            &cfg_state.key_bind_input,
            &add_modal_state.addr_input,
        ] {
            subscriptions.push(cx.subscribe(inp, |_this, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        subscriptions.push(cx.subscribe(
            &extra_launch_args_input,
            |this, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change | InputEvent::Blur) {
                    let val = input.read(cx).value().to_string();
                    if this.data.settings.extra_launch_args != val {
                        this.data.settings.extra_launch_args = val;
                        this.save_data();
                    }
                }
            },
        ));

        let hwnd_raw = extract_window_hwnd(window);
        let is_quitting = Arc::new(AtomicBool::new(false));
        {
            let entity_weak = cx.entity().downgrade();
            let quit_flag = Arc::clone(&is_quitting);
            window.on_window_should_close(cx, move |_window, cx| {
                if quit_flag.load(Ordering::SeqCst) {
                    return true;
                }
                let close_behavior = entity_weak
                    .read_with(cx, |app, _| app.data.settings.close_behavior)
                    .unwrap_or(CloseBehavior::Exit);
                if close_behavior == CloseBehavior::Tray && hwnd_raw != 0 {
                    hide_window_to_tray(hwnd_raw);
                    false
                } else {
                    let _ = entity_weak.update(cx, |app, _| {
                        app.backend.stop_auto_join(None);
                    });
                    cx.quit();
                    true
                }
            });
        }

        // Reactive background poller (150ms) inside GPUI async executor
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let ok = this.update_in(cx, |app, window, cx| {
                app.tick_background(window, cx);
            });
            if ok.is_err() {
                break;
            }
        })
        .detach();

        let mut servers_view_state = ServersViewState::default();
        servers_view_state.expanded_communities.clear();
        servers_view_state.expanded_communities.insert(initial_comm);

        let mut app = Self {
            backend,
            data,
            active_tab: NavTab::Servers,
            community_cache: HashMap::new(),
            a2s_cache: HashMap::new(),
            map_dict: HashMap::new(),
            online_stats: Vec::new(),
            map_lookup_index: build_map_lookup_index(&HashMap::new(), &[]),
            is_refreshing: false,
            fetch_seq: 0,
            countdown_sec: initial_refresh,
            last_tick_1s: Instant::now(),
            cs2_running: false,
            gsi_state: GsiLiveState::default(),
            auto_join: AutoJoinState::default(),
            auto_join_expanded: false,
            map_change_events: Vec::new(),
            prev_maps: HashMap::new(),
            last_history_sample_ms: 0,
            active_play: None,
            last_joined_server: None,
            servers_view_state,
            drawer_state: ServerDrawerState::default(),
            add_modal_state,
            cleaner_state: MapCleanerState::new(),
            analytics_state: AnalyticsViewState::default(),
            cfg_state,
            settings_status_msg: None,
            update_info: None,
            checking_update: true,
            update_banner_dismissed: false,
            toast: None,
            _tray: tray,
            hwnd_raw,
            is_quitting,
            search_input,
            monitor_kw_input,
            cleaner_search_input,
            cs2_path_input,
            steam_path_input,
            extra_launch_args_input,
            _subscriptions: subscriptions,
        };

        app.trigger_refresh(None);
        app
    }

    pub fn save_data(&self) {
        storage::save_persisted_data(&self.data);
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some((msg.into(), Instant::now()));
        cx.notify();
    }

    fn now_time_str() -> String {
        Local::now().format("%H:%M:%S").to_string()
    }

    fn push_aj_log(&mut self, text: String, kind: LogKind) {
        self.auto_join.logs.push(AutoJoinLogEntry {
            time: Self::now_time_str(),
            text,
            kind,
        });
        if self.auto_join.logs.len() > 40 {
            let excess = self.auto_join.logs.len() - 40;
            self.auto_join.logs.drain(0..excess);
        }
    }

    fn rebuild_map_index(&mut self) {
        let mut all_live = Vec::new();
        for comm in CommunityId::ALL {
            if let Some(list) = self.community_cache.get(&comm) {
                all_live.extend(list.iter().cloned());
            }
        }
        self.map_lookup_index = build_map_lookup_index(&self.map_dict, &all_live);
    }

    pub fn trigger_refresh(&mut self, force_comm: Option<CommunityId>) {
        self.fetch_seq += 1;
        let seq = self.fetch_seq;
        let comm = force_comm.unwrap_or(self.data.settings.active_community);
        self.is_refreshing = true;
        let extra: Vec<(String, u16)> = self
            .data
            .custom_servers
            .iter()
            .filter(|c| c.community.matches_tab(comm))
            .map(|c| (c.ip.clone(), c.port))
            .collect();
        self.backend.refresh_community(seq, comm, extra);
    }

    pub fn reload_cfg_workspace(&mut self, cx: &mut Context<Self>) {
        let cs2 = self.data.settings.cs2_path.clone();
        let steam = self.data.settings.steam_path.clone();
        let active = self.cfg_state.active_file.clone();
        self.backend.list_cfg_files(cs2.clone());
        self.backend.read_cfg_file(cs2, active);
        self.backend.load_cs2_user_keys(steam);
        cx.notify();
    }

    pub fn toggle_favorite(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.data.favorites.iter().position(|x| x == id) {
            self.data.favorites.remove(pos);
        } else {
            self.data.favorites.push(id.to_string());
        }
        self.save_data();
        cx.notify();
    }

    pub fn toggle_watch(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.data.watched_server_ids.iter().position(|x| x == id) {
            self.data.watched_server_ids.remove(pos);
            self.show_toast("已取消该服务器的换图监控", cx);
        } else {
            self.data.watched_server_ids.push(id.to_string());
            self.show_toast("已开启该服务器的换图桌面提醒", cx);
        }
        self.save_data();
    }

    pub fn open_inspector(&mut self, id: &str, cx: &mut Context<Self>) {
        let list = self.build_all_servers();
        if let Some(srv) = list.iter().find(|s| s.id == id) {
            self.drawer_state.open_server(srv);
            self.backend
                .probe_server_detail(srv.id.clone(), srv.ip.clone(), srv.port);
            cx.notify();
        }
    }

    pub fn copy_connect_address(&mut self, srv: &ServerItem, cx: &mut Context<Self>) {
        let cmd = format!("connect {}", srv.address);
        cx.write_to_clipboard(ClipboardItem::new_string(cmd.clone()));
        self.show_toast(format!("已复制：{cmd}"), cx);
    }

    pub fn delete_custom_server(&mut self, id: &str, cx: &mut Context<Self>) {
        self.data.custom_servers.retain(|c| c.id != id);
        self.save_data();
        self.show_toast("已删除自定义服务器", cx);
    }

    pub fn join_server(&mut self, srv: &ServerItem, cx: &mut Context<Self>) {
        self.last_joined_server = Some(LastJoinedServer {
            server_id: srv.id.clone(),
            server_name: srv.display_name.clone(),
            community: srv.community,
        });
        let s = &self.data.settings;
        let mode = game::effective_launch_mode(s.launch_mode, srv.community);
        match game::connect_to_server(
            &srv.ip,
            srv.port,
            mode,
            s.region_flag,
            &s.extra_launch_args,
        ) {
            Ok(_) => self.show_toast(format!("正在通过 Steam 连接 {}...", srv.display_name), cx),
            Err(e) => self.show_toast(format!("启动连接失败：{e}"), cx),
        }
    }

    pub fn start_or_toggle_auto_join(
        &mut self,
        srv: &ServerItem,
        override_threshold: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        if override_threshold.is_none() && self.auto_join.tasks.contains_key(&srv.id) {
            self.stop_auto_join_one(&srv.id, cx);
            return;
        }
        let max_p = srv.max_players.max(1);
        let offset = self.data.settings.auto_join_default_threshold_offset.max(1);
        let threshold = override_threshold.unwrap_or_else(|| max_p.saturating_sub(offset).max(1));
        let poll_delay_ms = self.data.settings.auto_join_poll_delay_ms.max(200);
        let concurrency = self.data.settings.auto_join_concurrency.max(1);
        let verify_timeout_sec = self.data.settings.auto_join_verify_timeout_sec.max(5);

        self.auto_join.tasks.insert(
            srv.id.clone(),
            AutoJoinTask {
                server: srv.clone(),
                target_max_players: threshold,
                poll_delay_ms,
                concurrency,
                attempts: 0,
                current_players: srv.players as i32,
                max_players: srv.max_players as i32,
                ping: srv.ping,
                elapsed_ms: 0,
            },
        );
        self.backend.start_auto_join(AutoJoinOptions {
            server_id: srv.id.clone(),
            server_name: srv.display_name.clone(),
            ip: srv.ip.clone(),
            port: srv.port,
            target_max_players: threshold,
            poll_delay_ms,
            concurrency,
            verify_timeout_sec,
        });
        self.show_toast(
            format!("已加入挤服队列：{} (≤{threshold}人)", srv.display_name),
            cx,
        );
    }

    pub fn stop_auto_join_one(&mut self, server_id: &str, cx: &mut Context<Self>) {
        self.auto_join.tasks.remove(server_id);
        self.backend.stop_auto_join(Some(server_id));
        cx.notify();
    }

    pub fn stop_all_auto_join(&mut self, cx: &mut Context<Self>) {
        self.auto_join.tasks.clear();
        self.auto_join.verifying = None;
        self.backend.stop_auto_join(None);
        self.show_toast("已停止全部自动挤服任务", cx);
    }

    pub fn build_all_servers(&self) -> Vec<ServerItem> {
        let active_comm = self.data.settings.active_community;
        let mut items = Vec::new();

        if let Some(raw_list) = self.community_cache.get(&active_comm) {
            for raw in raw_list {
                if raw.ip.is_empty() {
                    continue;
                }
                let addr = format!("{}:{}", raw.ip, raw.port);
                let a2s = self.a2s_cache.get(&addr);
                let a2s_online = a2s.map(|a| a.online).unwrap_or(false);
                let map_name = a2s
                    .filter(|a| a.online)
                    .and_then(|a| a.map.as_deref())
                    .filter(|m| !m.is_empty())
                    .unwrap_or(&raw.map)
                    .to_string();

                let api_map_matches = !a2s_online
                    || a2s.and_then(|a| a.map.as_deref()).unwrap_or("").is_empty()
                    || raw.map.is_empty()
                    || a2s
                        .and_then(|a| a.map.as_deref())
                        .unwrap_or("")
                        .trim()
                        .eq_ignore_ascii_case(raw.map.trim());

                let (map_display_name, map_difficulty) = resolve_map_meta(
                    &map_name,
                    if api_map_matches {
                        Some(raw.map_display_name.as_str())
                    } else {
                        None
                    },
                    if api_map_matches && !raw.map_difficulty.is_empty() {
                        Some(raw.map_difficulty.as_str())
                    } else {
                        None
                    },
                    &self.map_lookup_index,
                );

                let online = a2s_online || raw.online;
                let players = if a2s_online {
                    a2s.and_then(|a| a.players).unwrap_or(raw.players)
                } else {
                    raw.players
                };
                let max_players = if a2s_online {
                    a2s.and_then(|a| a.max_players).unwrap_or(raw.max_players)
                } else {
                    raw.max_players
                };
                let bots = if a2s_online {
                    a2s.and_then(|a| a.bots).unwrap_or(raw.bots)
                } else {
                    raw.bots
                };
                let ping = if a2s_online {
                    a2s.map(|a| a.ping).unwrap_or(raw.ping)
                } else {
                    raw.ping
                };

                items.push(ServerItem {
                    id: raw.id.clone(),
                    community: active_comm.into(),
                    display_name: raw.display_name.clone(),
                    full_title: a2s
                        .and_then(|a| a.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| raw.full_title.clone()),
                    ip: raw.ip.clone(),
                    port: raw.port,
                    address: addr,
                    region: raw.region.clone(),
                    group: raw.group.clone(),
                    group_order: raw.group_order,
                    sort: raw.sort,
                    map: map_name,
                    map_display_name,
                    map_difficulty,
                    map_workshop_id: raw.map_workshop_id,
                    players,
                    max_players,
                    bots,
                    ping,
                    online,
                    is_custom: false,
                    vac: a2s.and_then(|a| a.vac),
                    keywords: a2s
                        .and_then(|a| a.keywords.clone())
                        .unwrap_or_else(|| raw.tags.join(",")),
                    notes: String::new(),
                });
            }
        }

        for custom in &self.data.custom_servers {
            if !custom.community.matches_tab(active_comm) {
                continue;
            }
            let addr = format!("{}:{}", custom.ip, custom.port);
            let a2s = self.a2s_cache.get(&addr);
            let online = a2s.map(|a| a.online).unwrap_or(false);
            let map_name = a2s
                .and_then(|a| a.map.clone())
                .unwrap_or_default();
            let (map_display_name, map_difficulty) =
                resolve_map_meta(&map_name, None, None, &self.map_lookup_index);
            items.push(ServerItem {
                id: custom.id.clone(),
                community: custom.community,
                display_name: custom.name.clone(),
                full_title: a2s
                    .and_then(|a| a.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| custom.name.clone()),
                ip: custom.ip.clone(),
                port: custom.port,
                address: addr,
                region: custom.region.clone(),
                group: custom.group.clone(),
                group_order: 99,
                sort: 9999,
                map: map_name,
                map_display_name,
                map_difficulty,
                map_workshop_id: 0,
                players: a2s.and_then(|a| a.players).unwrap_or(0),
                max_players: a2s.and_then(|a| a.max_players).unwrap_or(64),
                bots: a2s.and_then(|a| a.bots).unwrap_or(0),
                ping: a2s.map(|a| a.ping).unwrap_or(-1),
                online,
                is_custom: true,
                vac: a2s.and_then(|a| a.vac),
                keywords: a2s.and_then(|a| a.keywords.clone()).unwrap_or_default(),
                notes: custom.notes.clone(),
            });
        }

        items
    }

    fn tick_background(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;

        // 1. Poll System Tray actions
        if let Some(tray) = &self._tray {
            let (tx, rx) = std::sync::mpsc::channel();
            tray.poll_actions(&tx);
            while let Ok(act) = rx.try_recv() {
                match act {
                    TrayAction::ShowWindow => {
                        restore_window_from_tray(self.hwnd_raw);
                        window.activate_window();
                        changed = true;
                    }
                    TrayAction::StopAutoJoin => {
                        self.stop_all_auto_join(cx);
                        changed = true;
                    }
                    TrayAction::Quit => {
                        self.is_quitting.store(true, Ordering::SeqCst);
                        self.backend.stop_auto_join(None);
                        cx.quit();
                        return;
                    }
                }
            }
        }

        // 2. Drain Backend Events
        let events = self.backend.drain_events();
        if !events.is_empty() {
            changed = true;
            let pre_servers = self.build_all_servers();
            for ev in events {
                self.handle_backend_event(ev, &pre_servers, window, cx);
            }
        }

        // 3. Auto-expire toast
        if let Some((_, t0)) = &self.toast {
            if t0.elapsed() >= Duration::from_secs(3) {
                self.toast = None;
                changed = true;
            }
        }

        // 4. 1-second heartbeat for refresh countdown & inspector re-probe
        if self.last_tick_1s.elapsed() >= Duration::from_secs(1) {
            self.last_tick_1s = Instant::now();
            let interval = self.data.settings.auto_refresh_interval_sec;
            if interval > 0 && !self.is_refreshing {
                if self.countdown_sec <= 1 {
                    self.countdown_sec = interval;
                    self.trigger_refresh(None);
                } else {
                    self.countdown_sec -= 1;
                }
                changed = true;
            }

            if let (Some(sid), Some(last)) =
                (self.drawer_state.server_id.clone(), self.drawer_state.last_probe)
            {
                if !self.drawer_state.loading && last.elapsed().as_secs() >= 5 {
                    let list = self.build_all_servers();
                    if let Some(srv) = list.iter().find(|s| s.id == sid) {
                        self.drawer_state.loading = true;
                        self.drawer_state.last_probe = Some(Instant::now());
                        self.backend
                            .probe_server_detail(srv.id.clone(), srv.ip.clone(), srv.port);
                        changed = true;
                    }
                }
            }
        }

        if changed {
            cx.notify();
        }
    }

    fn handle_backend_event(
        &mut self,
        ev: BackendEvent,
        _pre_servers: &[ServerItem],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            BackendEvent::StartupPreloaded {
                map_dict,
                online_stats,
                exg,
                zed,
                fys,
            } => {
                if !map_dict.is_empty() {
                    self.map_dict = map_dict;
                }
                if !online_stats.is_empty() {
                    self.online_stats = online_stats;
                }
                if !exg.is_empty() {
                    self.community_cache.insert(CommunityId::Exg, exg);
                }
                if !zed.is_empty() {
                    self.community_cache.insert(CommunityId::Zed, zed);
                }
                if !fys.is_empty() {
                    self.community_cache.insert(CommunityId::Fys, fys);
                }
                self.rebuild_map_index();
            }
            BackendEvent::PathsDetected(p) => {
                if !p.cs2_path.is_empty() {
                    self.data.settings.cs2_path = p.cs2_path.clone();
                    self.cs2_path_input
                        .update(cx, |s, cx| s.set_value(p.cs2_path.clone(), window, cx));
                    self.backend.ensure_gsi_config(p.cs2_path, true);
                }
                if !p.steam_path.is_empty() {
                    self.data.settings.steam_path = p.steam_path.clone();
                    self.steam_path_input
                        .update(cx, |s, cx| s.set_value(p.steam_path, window, cx));
                }
                self.save_data();
            }
            BackendEvent::RefreshComplete {
                seq,
                community,
                servers,
                a2s,
                cs2_running,
            } => {
                if seq < self.fetch_seq {
                    return;
                }
                self.is_refreshing = false;
                self.cs2_running = cs2_running;
                if !servers.is_empty() {
                    self.community_cache.insert(community, servers);
                }
                for (k, v) in a2s {
                    self.a2s_cache.insert(k, v);
                }
                self.rebuild_map_index();
                self.check_map_changes_and_sample();
            }
            BackendEvent::UpdateChecked { silent, result } => {
                self.checking_update = false;
                if !silent {
                    self.settings_status_msg = Some(if result.has_update {
                        format!("发现新版本 v{}", result.latest_version)
                    } else if let Some(err) = &result.error {
                        format!("检查更新失败：{err}")
                    } else {
                        format!("当前已是最新版本 v{}", result.current_version)
                    });
                }
                self.update_info = Some(result);
            }
            BackendEvent::ServerDetailProbed {
                server_id,
                info,
                players,
            } => {
                self.drawer_state.apply_probe(&server_id, info, players);
            }
            BackendEvent::AddServerTestResult(res) => {
                self.add_modal_state.apply_test_result(res, window, cx);
            }
            BackendEvent::MapScanCompleted(res) => {
                self.cleaner_state.scanning = false;
                self.cleaner_state.selected_paths.clear();
                self.cleaner_state.scan_result = Some(res);
            }
            BackendEvent::MapDeleteCompleted {
                move_to_trash,
                deleted_count,
                freed_bytes,
                errors,
            } => {
                self.cleaner_state.deleting = false;
                self.cleaner_state.selected_paths.clear();
                let verb = if move_to_trash { "移入回收站" } else { "永久删除" };
                if errors.is_empty() {
                    self.cleaner_state.status_msg = Some((
                        true,
                        format!(
                            "已成功{verb} {deleted_count} 个地图文件，释放 {}",
                            format_bytes(freed_bytes)
                        ),
                    ));
                } else {
                    self.cleaner_state.status_msg = Some((
                        false,
                        format!(
                            "已{verb} {deleted_count} 个文件，{} 个失败：{}",
                            errors.len(),
                            errors[0]
                        ),
                    ));
                }
                self.cleaner_state.scanning = true;
                self.backend.scan_maps(self.data.settings.cs2_path.clone());
            }
            BackendEvent::CfgFilesListed { cfg_dir, files } => {
                self.cfg_state.cfg_dir = cfg_dir;
                self.cfg_state.files = files;
            }
            BackendEvent::CfgFileRead {
                file_name,
                file_path,
                content,
                ..
            } => {
                self.cfg_state.active_file = file_name;
                self.cfg_state.active_file_path = file_path;
                self.cfg_state.dirty = false;
                self.cfg_state
                    .editor_state
                    .update(cx, |s, cx| s.set_value(content, window, cx));
            }
            BackendEvent::CfgFileSaved { file_name, result } => {
                self.cfg_state.saving = false;
                match result {
                    Ok(path) => {
                        self.cfg_state.dirty = false;
                        self.cfg_state.status_msg =
                            Some((true, format!("已保存 {file_name} -> {path}")));
                        self.backend
                            .list_cfg_files(self.data.settings.cs2_path.clone());
                    }
                    Err(e) => {
                        self.cfg_state.status_msg = Some((false, format!("保存失败：{e}")));
                    }
                }
            }
            BackendEvent::CfgFileDeleted { file_name, result } => match result {
                Ok(()) => {
                    self.cfg_state.status_msg = Some((true, format!("已删除 {file_name}")));
                    self.backend
                        .list_cfg_files(self.data.settings.cs2_path.clone());
                }
                Err(e) => {
                    self.cfg_state.status_msg = Some((false, format!("删除失败：{e}")));
                }
            },
            BackendEvent::Cs2UserKeysLoaded { found, bindings } => {
                self.cfg_state.user_keys_found = found;
                self.cfg_state.user_key_bindings = bindings;
            }
            BackendEvent::GsiUpdate { state, event } => {
                self.gsi_state = state;
                if let Some(ev) = event {
                    self.handle_gsi_play_event(ev);
                }
            }
            BackendEvent::GsiConfigChecked { installed, .. } => {
                self.gsi_state.config_installed = installed;
            }
            BackendEvent::GsiConfigInstalled(res) => match res {
                Ok(path) => {
                    self.gsi_state.config_installed = true;
                    self.show_toast(format!("GSI 配置已安装：{path}"), cx);
                }
                Err(e) => {
                    self.show_toast(format!("GSI 安装失败：{e}"), cx);
                }
            },
            BackendEvent::AutoJoin(aj_ev) => self.handle_auto_join_event(aj_ev),
        }
    }

    fn check_map_changes_and_sample(&mut self) {
        let current = self.build_all_servers();
        let now_ms = Utc::now().timestamp_millis();
        let watched_ids: HashSet<&str> = self
            .data
            .watched_server_ids
            .iter()
            .map(String::as_str)
            .collect();

        for srv in &current {
            if !srv.online || srv.map.is_empty() {
                continue;
            }
            if let Some(old_map) = self.prev_maps.get(&srv.id) {
                if !old_map.eq_ignore_ascii_case(&srv.map) {
                    let matched_kw = self.data.watched_map_keywords.iter().find(|kw| {
                        let k = kw.to_lowercase();
                        srv.map.to_lowercase().contains(&k)
                            || srv.map_display_name.to_lowercase().contains(&k)
                    });
                    let is_watched = watched_ids.contains(srv.id.as_str());
                    if is_watched || matched_kw.is_some() {
                        let display = if !srv.map_display_name.is_empty() {
                            srv.map_display_name.clone()
                        } else {
                            srv.map.clone()
                        };
                        self.map_change_events.insert(
                            0,
                            MapChangeEvent {
                                id: format!("mc-{}-{}", srv.id, now_ms),
                                time: Self::now_time_str(),
                                server_id: srv.id.clone(),
                                server_name: srv.display_name.clone(),
                                community: srv.community,
                                old_map: old_map.clone(),
                                new_map: srv.map.clone(),
                                new_map_display_name: display.clone(),
                                difficulty: srv.map_difficulty,
                                is_keyword_match: matched_kw.is_some(),
                                matched_keyword: matched_kw.cloned(),
                            },
                        );
                        if self.map_change_events.len() > 50 {
                            self.map_change_events.truncate(50);
                        }
                        if self.data.settings.map_watch_notify_sound
                            && self.data.settings.sound_enabled
                        {
                            sound::play_success_sound(self.data.settings.sound_volume);
                        }
                        if self.data.settings.desktop_notification {
                            notify::show_notification(
                                "换图提醒 · 99x launcher".to_string(),
                                format!("{} 已切换地图：{}", srv.display_name, display),
                            );
                        }
                    }
                }
            }
            self.prev_maps.insert(srv.id.clone(), srv.map.clone());
        }

        // Sample server history every 5 minutes
        if now_ms - self.last_history_sample_ms >= 300_000 {
            self.last_history_sample_ms = now_ms;
            for srv in &current {
                if !srv.online {
                    continue;
                }
                let list = self.data.server_history.entry(srv.id.clone()).or_default();
                list.push(ServerHistoryPoint {
                    timestamp: now_ms,
                    players: srv.players,
                    max_players: srv.max_players,
                });
                if list.len() > 144 {
                    let excess = list.len() - 144;
                    list.drain(0..excess);
                }
            }
            self.save_data();
        }
    }

    fn handle_gsi_play_event(&mut self, ev: GsiPlayEvent) {
        let now = ev.timestamp;
        match ev.event_type {
            GsiEventType::MapStart => {
                self.flush_active_play_session(now, true);
                let (sid, sname, comm) = self
                    .last_joined_server
                    .as_ref()
                    .map(|j| (j.server_id.clone(), j.server_name.clone(), j.community))
                    .unwrap_or_else(|| {
                        (
                            "gsi-local".to_string(),
                            "CS2 服务器".to_string(),
                            self.data.settings.active_community.into(),
                        )
                    });
                self.active_play = Some(ActivePlaySession {
                    session_id: format!("ps-{now}"),
                    map_key: ev.map,
                    server_id: sid,
                    server_name: sname,
                    community: comm,
                    started_at_ms: now,
                    last_flushed_at_ms: now,
                    rounds_played: ev.round_number.max(0) as u32,
                    source: "gsi".to_string(),
                });
            }
            GsiEventType::RoundIncrement | GsiEventType::Heartbeat => {
                if let Some(sess) = &mut self.active_play {
                    sess.rounds_played = sess.rounds_played.max(ev.round_number.max(0) as u32);
                }
                self.flush_active_play_session(now, false);
            }
            GsiEventType::MapEnd => {
                self.flush_active_play_session(now, true);
            }
        }
    }

    fn flush_active_play_session(&mut self, now_ms: i64, finalize: bool) {
        let Some(sess) = self.active_play.as_mut() else {
            return;
        };
        let delta_sec = ((now_ms - sess.last_flushed_at_ms) / 1000).max(0) as u32;
        if delta_sec > 0 {
            sess.last_flushed_at_ms = now_ms;
            let (cn, diff) = resolve_map_meta(&sess.map_key, None, None, &self.map_lookup_index);
            let rec = self
                .data
                .map_play_stats
                .entry(sess.map_key.clone())
                .or_insert_with(|| MapPlayRecord {
                    map: sess.map_key.clone(),
                    map_display_name: cn.clone(),
                    difficulty: diff.label().to_string(),
                    play_count: 1,
                    round_count: sess.rounds_played,
                    total_minutes: 0.0,
                    last_played_at: Utc::now().to_rfc3339(),
                    last_server_name: sess.server_name.clone(),
                });
            rec.total_minutes += delta_sec as f64 / 60.0;
            rec.round_count = rec.round_count.max(sess.rounds_played);
            rec.last_played_at = Utc::now().to_rfc3339();
        }
        if finalize {
            let total_dur = ((now_ms - sess.started_at_ms) / 1000).max(0) as u32;
            if total_dur >= 20 {
                let (cn, diff) =
                    resolve_map_meta(&sess.map_key, None, None, &self.map_lookup_index);
                self.data.play_sessions.push(PlaySessionLog {
                    id: sess.session_id.clone(),
                    server_id: sess.server_id.clone(),
                    server_name: sess.server_name.clone(),
                    community: sess.community,
                    map: sess.map_key.clone(),
                    map_display_name: cn,
                    difficulty: diff.label().to_string(),
                    joined_at: chrono::DateTime::from_timestamp_millis(sess.started_at_ms)
                        .map(|d| d.to_rfc3339())
                        .unwrap_or_else(|| Utc::now().to_rfc3339()),
                    ended_at: Some(Utc::now().to_rfc3339()),
                    duration_minutes: total_dur as f64 / 60.0,
                    rounds_played: sess.rounds_played,
                    source: Some(sess.source.clone()),
                });
                if self.data.play_sessions.len() > 200 {
                    let excess = self.data.play_sessions.len() - 200;
                    self.data.play_sessions.drain(0..excess);
                }
            }
            self.active_play = None;
            self.save_data();
        }
    }

    fn handle_auto_join_event(&mut self, ev: AutoJoinEvent) {
        match ev {
            AutoJoinEvent::Tick {
                server_id,
                attempts,
                current_players,
                max_players,
                ping,
                elapsed_ms,
                ..
            } => {
                if let Some(t) = self.auto_join.tasks.get_mut(&server_id) {
                    t.attempts = attempts;
                    t.current_players = current_players;
                    t.max_players = max_players;
                    t.ping = ping;
                    t.elapsed_ms = elapsed_ms;
                }
            }
            AutoJoinEvent::Attempt {
                server_id,
                server_name,
                ip,
                port,
                current_players,
                max_players,
                ..
            } => {
                self.push_aj_log(
                    format!(
                        "发现空位！{server_name} ({current_players}/{max_players})，正在唤起 CS2 连接..."
                    ),
                    LogKind::Success,
                );
                let community = self
                    .auto_join
                    .tasks
                    .get(&server_id)
                    .map(|t| t.server.community)
                    .unwrap_or_else(|| {
                        if server_id.starts_with("zed_") {
                            ServerCommunity::Zed
                        } else if server_id.starts_with("fys_") {
                            ServerCommunity::Fys
                        } else if server_id.starts_with("exg_") {
                            ServerCommunity::Exg
                        } else {
                            self.data.settings.active_community.into()
                        }
                    });
                let s = &self.data.settings;
                let mode = game::effective_launch_mode(s.launch_mode, community);
                let _ = game::connect_to_server(
                    &ip,
                    port,
                    mode,
                    s.region_flag,
                    &s.extra_launch_args,
                );
                if s.sound_enabled {
                    sound::play_success_sound(s.sound_volume);
                }
                if s.desktop_notification {
                    notify::show_notification(
                        "挤服发现空位 · 99x launcher".to_string(),
                        format!("正在连接 {server_name} ({current_players}/{max_players})"),
                    );
                }
                self.last_joined_server = Some(LastJoinedServer {
                    server_id,
                    server_name,
                    community,
                });
            }
            AutoJoinEvent::Verify(v) => {
                self.auto_join.verifying = v;
            }
            AutoJoinEvent::Confirmed { server_name, .. } => {
                self.auto_join.verifying = None;
                self.auto_join.tasks.clear();
                self.push_aj_log(format!("已确认成功进入 {server_name}！"), LogKind::Success);
            }
            AutoJoinEvent::Resumed {
                server_name,
                reason,
                possible_reserved_slot,
                ..
            } => {
                self.auto_join.verifying = None;
                let msg = if possible_reserved_slot {
                    format!("疑似遇到预留通道满员 ({server_name})，已自动恢复轮询")
                } else {
                    match reason {
                        ResumeReason::Manual => format!("手动触发立即继续挤服：{server_name}"),
                        ResumeReason::GsiNotInGame => {
                            format!("GSI 未检测到进入 {server_name}，已自动恢复轮询")
                        }
                        ResumeReason::Cs2NotRunning => {
                            format!("CS2 未运行 ({server_name})，已自动恢复轮询")
                        }
                    }
                };
                self.push_aj_log(msg, LogKind::Warn);
            }
        }
    }
}

impl Render for LauncherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let all_servers = self.build_all_servers();

        let total_online_players: u32 = all_servers
            .iter()
            .filter(|s| s.online)
            .map(|s| s.players)
            .sum();
        let total_online_servers = all_servers.iter().filter(|s| s.online).count();
        let has_auto_join = !self.auto_join.tasks.is_empty() || self.auto_join.verifying.is_some();
        let watched_count =
            self.data.watched_server_ids.len() + self.data.watched_map_keywords.len();
        let has_update = self
            .update_info
            .as_ref()
            .map(|u| u.has_update)
            .unwrap_or(false);

        let nav_idx = match self.active_tab {
            NavTab::Servers => Some(0),
            NavTab::Monitor => Some(1),
            NavTab::Cfg => Some(2),
            NavTab::Cleaner => Some(3),
            NavTab::Analytics => Some(4),
            NavTab::Settings => None,
        };

        let (portal_label, portal_url) = self.data.settings.active_community.portal_info();
        let theme_icon = match self.data.settings.theme {
            ThemeMode::System => IconName::Monitor,
            ThemeMode::Light => IconName::Sun,
            ThemeMode::Dark => IconName::Moon,
        };

        let inspected_server = self
            .drawer_state
            .server_id
            .as_deref()
            .and_then(|id| all_servers.iter().find(|s| s.id == id))
            .cloned();

        let gsi_txt = if self.gsi_state.connected && self.gsi_state.in_game {
            format!(
                "GSI: {} (R{})",
                self.gsi_state.map, self.gsi_state.round_number
            )
        } else if self.gsi_state.connected {
            "GSI: 主菜单待机".to_string()
        } else if self.gsi_state.config_installed {
            "GSI: 已就绪".to_string()
        } else {
            "GSI: 未启用".to_string()
        };

        let refresh_txt = if self.is_refreshing {
            "刷新中...".to_string()
        } else if self.data.settings.auto_refresh_interval_sec > 0 {
            format!("自动刷新 {}s", self.countdown_sec)
        } else {
            "手动刷新".to_string()
        };

        let is_maximized = window.is_maximized();
        let mut root = v_flex()
            .relative()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            // 1. Custom 48px Native Header Bar: ONLY empty middle spacer has WindowControlArea::Drag
            //    so ALL tabs & buttons receive 100% reliable clicks on Windows!
            .child(
                h_flex()
                    .w_full()
                    .h(px(48.))
                    .flex_shrink_0()
                    .pl_3p5()
                    .items_center()
                    .bg(theme.title_bar)
                    .border_b_1()
                    .border_color(theme.title_bar_border)
                    // Left: Brand + Medium Workspace TabBar (clickable, NOT drag area)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_3p5()
                            .flex_shrink_0()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .px_2p5()
                                            .py(px(3.))
                                            .rounded_md()
                                            .bg(theme.primary)
                                            .text_sm()
                                            .font_family(theme.mono_font_family.clone())
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                            .text_color(theme.primary_foreground)
                                            .child("99x"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.foreground)
                                            .child("launcher"),
                                    ),
                            )
                            .child(
                                TabBar::new("main_workspace_tabs")
                                    .segmented()
                                    .when_some(nav_idx, |tb, idx| tb.selected_index(idx))
                                    .on_click(cx.listener(|this, idx: &usize, _, cx| {
                                        let next = match *idx {
                                            0 => NavTab::Servers,
                                            1 => NavTab::Monitor,
                                            2 => NavTab::Cfg,
                                            3 => NavTab::Cleaner,
                                            _ => NavTab::Analytics,
                                        };
                                        this.active_tab = next;
                                        if next == NavTab::Cfg && this.cfg_state.files.is_empty() {
                                            this.reload_cfg_workspace(cx);
                                        }
                                        if next == NavTab::Cleaner
                                            && this.cleaner_state.scan_result.is_none()
                                            && !this.cleaner_state.scanning
                                        {
                                            this.cleaner_state.scanning = true;
                                            this.backend
                                                .scan_maps(this.data.settings.cs2_path.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        Tab::new().child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_sm()
                                                .child(Icon::new(IconName::Server).small())
                                                .child("服务器"),
                                        ),
                                    )
                                    .child(
                                        Tab::new().child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_sm()
                                                .child(Icon::new(IconName::Bell).small())
                                                .child(if watched_count > 0 {
                                                    format!("换图监控 ({watched_count})")
                                                } else {
                                                    "换图监控".to_string()
                                                }),
                                        ),
                                    )
                                    .child(
                                        Tab::new().child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_sm()
                                                .child(Icon::new(IconName::Code).small())
                                                .child("CFG 工作室"),
                                        ),
                                    )
                                    .child(
                                        Tab::new().child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_sm()
                                                .child(Icon::new(IconName::HardDrive).small())
                                                .child("地图清理"),
                                        ),
                                    )
                                    .child(
                                        Tab::new().child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .text_sm()
                                                .child(Icon::new(IconName::ChartLine).small())
                                                .child("统计分析"),
                                        ),
                                    ),
                            ),
                    )
                    // Middle flexible drag area (ONLY this region handles Windows HTCAPTION drag)
                    .child(
                        div()
                            .id("header_drag_spacer")
                            .flex_1()
                            .h_full()
                            .min_w(px(24.))
                            .window_control_area(WindowControlArea::Drag),
                    )
                    // Right: Utility Buttons (clickable, NOT drag area)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .pr_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("tb_portal")
                                    .ghost()
                                    .small()
                                    .icon(IconName::ExternalLink)
                                    .label(portal_label)
                                    .on_click(move |_, _, _| {
                                        let _ = open::that(portal_url);
                                    }),
                            )
                            .child(
                                Button::new("tb_theme")
                                    .ghost()
                                    .small()
                                    .icon(theme_icon)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let next = this.data.settings.theme.cycle();
                                        this.data.settings.theme = next;
                                        this.save_data();
                                        apply_theme_mode(next, cx);
                                        this.show_toast(
                                            format!("主题已切换：{}", next.label()),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("tb_settings")
                                    .ghost()
                                    .small()
                                    .icon(
                                        Icon::new(IconName::Settings).text_color(
                                            if self.active_tab == NavTab::Settings {
                                                theme.primary
                                            } else if has_update {
                                                theme.danger
                                            } else {
                                                theme.foreground
                                            },
                                        ),
                                    )
                                    .label("设置")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.active_tab = NavTab::Settings;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // Far Right: Native Windows Caption Controls
                    .child(
                        h_flex()
                            .h_full()
                            .items_center()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .id("win_btn_min")
                                    .w(px(46.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(theme.muted_foreground)
                                    .hover(|s| s.bg(theme.secondary).text_color(theme.foreground))
                                    .window_control_area(WindowControlArea::Min)
                                    .child(Icon::new(IconName::WindowMinimize).small()),
                            )
                            .child(
                                div()
                                    .id("win_btn_max")
                                    .w(px(46.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(theme.muted_foreground)
                                    .hover(|s| s.bg(theme.secondary).text_color(theme.foreground))
                                    .window_control_area(WindowControlArea::Max)
                                    .child(
                                        Icon::new(if is_maximized {
                                            IconName::WindowRestore
                                        } else {
                                            IconName::WindowMaximize
                                        })
                                        .small(),
                                    ),
                            )
                            .child(
                                div()
                                    .id("win_btn_close")
                                    .w(px(46.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(theme.muted_foreground)
                                    .hover(|s| s.bg(theme.danger).text_color(gpui_kit::white()))
                                    .window_control_area(WindowControlArea::Close)
                                    .child(Icon::new(IconName::WindowClose).small()),
                            ),
                    ),
            );

        // 2. Optional Update Banner
        if let Some(upd) = self.update_info.clone() {
            if upd.has_update && !self.update_banner_dismissed {
                let dl = upd.download_url.clone();
                let rel = upd.release_url.clone();
                root = root.child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_1p5()
                        .bg(theme.primary.opacity(0.12))
                        .border_b_1()
                        .border_color(theme.primary.opacity(0.3))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Download).small().text_color(theme.primary))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child(format!(
                                            "发现新版本 v{}（当前 v{}）",
                                            upd.latest_version, upd.current_version
                                        )),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new("upd_log")
                                        .ghost()
                                        .xsmall()
                                        .label("更新日志")
                                        .on_click(move |_, _, _| {
                                            let _ = open::that(&rel);
                                        }),
                                )
                                .child(
                                    Button::new("upd_dl")
                                        .primary()
                                        .xsmall()
                                        .label("下载更新")
                                        .on_click(move |_, _, _| {
                                            let _ = open::that(&dl);
                                        }),
                                )
                                .child(
                                    Button::new("upd_close")
                                        .ghost()
                                        .xsmall()
                                        .icon(IconName::X)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.update_banner_dismissed = true;
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            }
        }

        // 3. Main Content Workspace + Optional Right Server Inspector
        let main_area = match self.active_tab {
            NavTab::Servers => render_servers_view(self, &all_servers, window, cx).into_any_element(),
            NavTab::Monitor => {
                render_map_monitor_view(self, &all_servers, window, cx).into_any_element()
            }
            NavTab::Cfg => render_cfg_manager_view(self, window, cx).into_any_element(),
            NavTab::Cleaner => render_map_cleaner_view(self, window, cx).into_any_element(),
            NavTab::Analytics => render_analytics_view(self, window, cx).into_any_element(),
            NavTab::Settings => render_settings_view(self, window, cx).into_any_element(),
        };

        let inspector_el = inspected_server
            .as_ref()
            .map(|srv| render_server_inspector(self, srv, window, cx));

        root = root.child(
            h_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(div().flex_1().min_w_0().h_full().child(main_area))
                .when_some(inspector_el, |el, insp| el.child(insp)),
        );

        // 4. Floating Auto-Join Queue Bar
        if has_auto_join {
            root = root.child(render_auto_join_bar(self, window, cx));
        }

        // 5. Native GPUI Kit Bottom StatusBar (larger readable telemetry)
        root = root.child(
            StatusBar::new()
                .py_1p5()
                .px_4()
                .left(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(status_dot(theme.primary, 8.0))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(format!(
                                    "{} · {} 在线 / {} 服",
                                    self.data.settings.active_community.badge(),
                                    total_online_players,
                                    total_online_servers
                                )),
                        ),
                )
                .left(
                    div()
                        .text_size(px(13.))
                        .text_color(if self.cs2_running {
                            theme.success
                        } else {
                            theme.muted_foreground
                        })
                        .child(if self.cs2_running {
                            "CS2 运行中"
                        } else {
                            "CS2 未运行"
                        }),
                )
                .left(
                    div()
                        .text_size(px(13.))
                        .text_color(if self.gsi_state.connected {
                            theme.success
                        } else {
                            theme.muted_foreground
                        })
                        .child(gsi_txt),
                )
                .right(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.muted_foreground)
                        .child(format!("v{}", updater::app_version())),
                )
                .right(
                    Button::new("status_refresh_btn")
                        .ghost()
                        .small()
                        .icon(IconName::RefreshCw)
                        .label(refresh_txt)
                        .disabled(self.is_refreshing)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.trigger_refresh(None);
                            cx.notify();
                        })),
                ),
        );

        // 6. Add Custom Server Modal Overlay
        if self.add_modal_state.open {
            root = root.child(render_add_server_modal(self, window, cx));
        }

        // 7. Floating Toast Pill
        if let Some((msg, _)) = &self.toast {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(40.))
                    .right(px(20.))
                    .px_3p5()
                    .py_2()
                    .rounded_lg()
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.border)
                    .text_xs()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.popover_foreground)
                    .child(msg.clone()),
            );
        }

        root
    }
}

#[cfg(windows)]
fn extract_window_hwnd(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window) {
        Ok(handle) => match handle.as_raw() {
            RawWindowHandle::Win32(h) => h.hwnd.get(),
            _ => 0,
        },
        Err(_) => 0,
    }
}

#[cfg(not(windows))]
fn extract_window_hwnd(_window: &Window) -> isize {
    0
}

#[cfg(windows)]
fn hide_window_to_tray(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    if hwnd != 0 {
        unsafe {
            ShowWindow(hwnd as _, SW_HIDE);
        }
    }
}

#[cfg(not(windows))]
fn hide_window_to_tray(_hwnd: isize) {}

#[cfg(windows)]
fn restore_window_from_tray(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    if hwnd != 0 {
        unsafe {
            let h = hwnd as _;
            ShowWindow(h, SW_SHOW);
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
    }
}

#[cfg(not(windows))]
fn restore_window_from_tray(_hwnd: isize) {}
