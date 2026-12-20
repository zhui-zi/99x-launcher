pub mod a2s;
pub mod auto_join;
pub mod cfg_manager;
pub mod community;
pub mod game;
pub mod gsi;
pub mod map_cleaner;
pub mod notify;
pub mod sound;
pub mod storage;
pub mod tray;
pub mod updater;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};

use reqwest::Client;
use tokio::runtime::Runtime;

use crate::models::{
    A2SInfoResult, A2SPlayersResult, AutoJoinOptions, CfgFileInfo, CommunityId, ExgOnlineStatPoint,
    GsiLiveState, GsiPlayEvent, MapDictValue, MapScanResult, NormalizedCommunityServer,
    UpdateCheckResult,
};
use crate::services::auto_join::{AutoJoinEvent, AutoJoinService};
use crate::services::game::DetectedPaths;
use crate::services::gsi::GsiService;

#[allow(dead_code)]
#[derive(Debug)]
pub enum BackendEvent {
    StartupPreloaded {
        map_dict: HashMap<String, MapDictValue>,
        online_stats: Vec<ExgOnlineStatPoint>,
        exg: Vec<NormalizedCommunityServer>,
        zed: Vec<NormalizedCommunityServer>,
        fys: Vec<NormalizedCommunityServer>,
    },
    PathsDetected(DetectedPaths),
    RefreshComplete {
        seq: u64,
        community: CommunityId,
        servers: Vec<NormalizedCommunityServer>,
        a2s: HashMap<String, A2SInfoResult>,
        cs2_running: bool,
    },
    UpdateChecked {
        silent: bool,
        result: UpdateCheckResult,
    },
    ServerDetailProbed {
        server_id: String,
        info: A2SInfoResult,
        players: A2SPlayersResult,
    },
    AddServerTestResult(A2SInfoResult),
    MapScanCompleted(MapScanResult),
    MapDeleteCompleted {
        move_to_trash: bool,
        deleted_count: usize,
        freed_bytes: u64,
        errors: Vec<String>,
    },
    CfgFilesListed {
        cfg_dir: String,
        files: Vec<CfgFileInfo>,
    },
    CfgFileRead {
        file_name: String,
        exists: bool,
        file_path: String,
        content: String,
    },
    CfgFileSaved {
        file_name: String,
        result: Result<String, String>,
    },
    CfgFileDeleted {
        file_name: String,
        result: Result<(), String>,
    },
    Cs2UserKeysLoaded {
        found: bool,
        bindings: HashMap<String, String>,
    },
    GsiUpdate {
        state: GsiLiveState,
        event: Option<GsiPlayEvent>,
    },
    GsiConfigChecked {
        installed: bool,
        file_path: String,
    },
    GsiConfigInstalled(Result<String, String>),
    AutoJoin(AutoJoinEvent),
}

type WakeCallback = Arc<dyn Fn() + Send + Sync>;

pub struct Backend {
    pub rt: Runtime,
    pub client: Client,
    pub gsi: GsiService,
    pub auto_join: AutoJoinService,
    tx: mpsc::Sender<BackendEvent>,
    rx: mpsc::Receiver<BackendEvent>,
    repaint_ctx: Arc<Mutex<Option<WakeCallback>>>,
}

impl Backend {
    pub fn new() -> Self {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .expect("failed to build Tokio runtime");

        let client = community::build_http_client();
        let (tx, rx) = mpsc::channel();
        let repaint_ctx: Arc<Mutex<Option<WakeCallback>>> = Arc::new(Mutex::new(None));

        let gsi = GsiService::new();
        gsi.start_server(rt.handle());

        // Forward GSI updates to UI channel
        {
            let mut gsi_rx = gsi.subscribe();
            let tx_c = tx.clone();
            let ctx_c = Arc::clone(&repaint_ctx);
            rt.spawn(async move {
                loop {
                    match gsi_rx.recv().await {
                        Ok(u) => {
                            let _ = tx_c.send(BackendEvent::GsiUpdate {
                                state: u.state,
                                event: u.event,
                            });
                            request_repaint(&ctx_c);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
        }

        let tx_aj = tx.clone();
        let ctx_aj = Arc::clone(&repaint_ctx);
        let auto_join = AutoJoinService::new(
            gsi.clone(),
            rt.handle().clone(),
            Arc::new(move |ev| {
                let _ = tx_aj.send(BackendEvent::AutoJoin(ev));
                request_repaint(&ctx_aj);
            }),
        );

        Self {
            rt,
            client,
            gsi,
            auto_join,
            tx,
            rx,
            repaint_ctx,
        }
    }

    #[allow(dead_code)]
    pub fn set_wake_callback(&self, cb: WakeCallback) {
        let mut guard = self.repaint_ctx.lock().unwrap();
        *guard = Some(cb);
    }

    pub fn drain_events(&self) -> Vec<BackendEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    fn send(&self, ev: BackendEvent) {
        let _ = self.tx.send(ev);
        request_repaint(&self.repaint_ctx);
    }

    pub fn startup_preload(&self) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn(async move {
            let (map_dict, online_stats, exg, zed, fys) = tokio::join!(
                community::fetch_exg_map_dict(&client),
                community::fetch_exg_online_stats(&client),
                community::fetch_community_servers(&client, CommunityId::Exg),
                community::fetch_community_servers(&client, CommunityId::Zed),
                community::fetch_community_servers(&client, CommunityId::Fys),
            );
            let _ = tx.send(BackendEvent::StartupPreloaded {
                map_dict,
                online_stats,
                exg,
                zed,
                fys,
            });
            request_repaint(&ctx);
        });
    }

    pub fn detect_paths_async(&self) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let detected = game::detect_game_paths();
            let _ = tx.send(BackendEvent::PathsDetected(detected));
            request_repaint(&ctx);
        });
    }

    pub fn refresh_community(
        &self,
        seq: u64,
        community_id: CommunityId,
        extra_targets: Vec<(String, u16)>,
    ) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn(async move {
            let (servers, cs2_running) = tokio::join!(
                community::fetch_community_servers(&client, community_id),
                async {
                    tokio::task::spawn_blocking(game::is_cs2_running)
                        .await
                        .unwrap_or(false)
                }
            );

            let mut targets = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for s in &servers {
                let key = format!("{}:{}", s.ip, s.port);
                if seen.insert(key) {
                    targets.push((s.ip.clone(), s.port));
                }
            }
            for (ip, port) in extra_targets {
                let key = format!("{ip}:{port}");
                if seen.insert(key) {
                    targets.push((ip, port));
                }
            }

            let a2s = if targets.is_empty() {
                HashMap::new()
            } else {
                a2s::query_servers_batch(targets, 14, 1400).await
            };

            let _ = tx.send(BackendEvent::RefreshComplete {
                seq,
                community: community_id,
                servers,
                a2s,
                cs2_running,
            });
            request_repaint(&ctx);
        });
    }

    pub fn check_update(&self, silent: bool) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn(async move {
            let result = updater::check_for_updates(&client).await;
            let _ = tx.send(BackendEvent::UpdateChecked { silent, result });
            request_repaint(&ctx);
        });
    }

    pub fn probe_server_detail(&self, server_id: String, ip: String, port: u16) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn(async move {
            let (info, players) = tokio::join!(
                a2s::query_a2s_info(&ip, port, 2200),
                a2s::query_a2s_players(&ip, port, 2500),
            );
            let _ = tx.send(BackendEvent::ServerDetailProbed {
                server_id,
                info,
                players,
            });
            request_repaint(&ctx);
        });
    }

    pub fn test_custom_server(&self, ip: String, port: u16) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn(async move {
            let res = a2s::query_a2s_info(&ip, port, 2200).await;
            let _ = tx.send(BackendEvent::AddServerTestResult(res));
            request_repaint(&ctx);
        });
    }

    pub fn scan_maps(&self, cs2_path: String) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn(async move {
            let res = map_cleaner::scan_cs2_map_files(&client, &cs2_path).await;
            let _ = tx.send(BackendEvent::MapScanCompleted(res));
            request_repaint(&ctx);
        });
    }

    pub fn delete_maps(&self, paths: Vec<String>, move_to_trash: bool) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let (deleted_count, freed_bytes, errors) =
                map_cleaner::delete_map_files(paths, move_to_trash);
            let _ = tx.send(BackendEvent::MapDeleteCompleted {
                move_to_trash,
                deleted_count,
                freed_bytes,
                errors,
            });
            request_repaint(&ctx);
        });
    }

    pub fn list_cfg_files(&self, cs2_path: String) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let (cfg_dir, files) = cfg_manager::list_cfg_files(&cs2_path);
            let _ = tx.send(BackendEvent::CfgFilesListed { cfg_dir, files });
            request_repaint(&ctx);
        });
    }

    pub fn read_cfg_file(&self, cs2_path: String, file_name: String) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let (exists, file_path, content) = cfg_manager::read_cfg_file(&cs2_path, &file_name);
            let _ = tx.send(BackendEvent::CfgFileRead {
                file_name,
                exists,
                file_path,
                content,
            });
            request_repaint(&ctx);
        });
    }

    pub fn save_cfg_file(&self, cs2_path: String, file_name: String, content: String) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let result = cfg_manager::write_cfg_file(&cs2_path, &file_name, &content);
            let _ = tx.send(BackendEvent::CfgFileSaved { file_name, result });
            request_repaint(&ctx);
        });
    }

    #[allow(dead_code)]
    pub fn delete_cfg_file(&self, cs2_path: String, file_name: String) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let result = cfg_manager::delete_cfg_file(&cs2_path, &file_name);
            let _ = tx.send(BackendEvent::CfgFileDeleted { file_name, result });
            request_repaint(&ctx);
        });
    }

    pub fn load_cs2_user_keys(&self, steam_path: String) {
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let (found, _, bindings) = cfg_manager::read_cs2_user_keys(&steam_path);
            let _ = tx.send(BackendEvent::Cs2UserKeysLoaded { found, bindings });
            request_repaint(&ctx);
        });
    }

    pub fn ensure_gsi_config(&self, cs2_path: String, auto_install: bool) {
        let gsi = self.gsi.clone();
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let (mut installed, mut file_path) = gsi.check_config_installed(&cs2_path);
            if !installed && auto_install && !cs2_path.is_empty() {
                if let Ok(path) = gsi.install_config(&cs2_path) {
                    installed = true;
                    file_path = path;
                }
            }
            let _ = tx.send(BackendEvent::GsiConfigChecked {
                installed,
                file_path,
            });
            request_repaint(&ctx);
        });
    }

    #[allow(dead_code)]
    pub fn install_gsi_config(&self, cs2_path: String) {
        let gsi = self.gsi.clone();
        let tx = self.tx.clone();
        let ctx = Arc::clone(&self.repaint_ctx);
        self.rt.spawn_blocking(move || {
            let res = gsi.install_config(&cs2_path);
            let _ = tx.send(BackendEvent::GsiConfigInstalled(res));
            request_repaint(&ctx);
        });
    }

    pub fn start_auto_join(&self, options: AutoJoinOptions) {
        self.auto_join.start(options);
    }

    pub fn stop_auto_join(&self, server_id: Option<&str>) {
        self.auto_join.stop(server_id);
    }

    pub fn confirm_auto_join(&self) {
        self.auto_join.confirm_success();
    }

    pub fn resume_auto_join(&self) {
        self.auto_join.resume_now();
    }

    #[allow(dead_code)]
    pub fn emit_synthetic(&self, ev: BackendEvent) {
        self.send(ev);
    }
}

fn request_repaint(ctx_lock: &Arc<Mutex<Option<WakeCallback>>>) {
    if let Ok(guard) = ctx_lock.lock() {
        if let Some(cb) = guard.as_ref() {
            cb();
        }
    }
}
