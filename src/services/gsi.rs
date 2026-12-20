use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use crate::models::{GsiEventType, GsiLiveState, GsiPlayEvent};

pub const GSI_PORT: u16 = 49970;
pub const GSI_CFG_FILENAME: &str = "gamestate_integration_99xlauncher.cfg";

#[derive(Debug, Clone)]
pub struct GsiUpdate {
    pub state: GsiLiveState,
    pub event: Option<GsiPlayEvent>,
}

struct TrackerInner {
    state: GsiLiveState,
    last_tracked_map: String,
    last_tracked_round: i32,
    last_tracked_round_phase: String,
    last_tracked_map_phase: String,
}

#[derive(Clone)]
pub struct GsiService {
    inner: Arc<Mutex<TrackerInner>>,
    tx: broadcast::Sender<GsiUpdate>,
}

impl GsiService {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(128);
        Self {
            inner: Arc::new(Mutex::new(TrackerInner {
                state: GsiLiveState::default(),
                last_tracked_map: String::new(),
                last_tracked_round: -1,
                last_tracked_round_phase: String::new(),
                last_tracked_map_phase: String::new(),
            })),
            tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<GsiUpdate> {
        self.tx.subscribe()
    }

    pub fn get_state(&self) -> GsiLiveState {
        self.inner.lock().unwrap().state.clone()
    }

    pub fn check_config_installed(&self, cs2_path: &str) -> (bool, String) {
        let file_path = get_gsi_config_path(cs2_path);
        let path_str = file_path.to_string_lossy().into_owned();
        let installed = !file_path.as_os_str().is_empty() && file_path.exists();
        if installed {
            let desired = build_gsi_config_content();
            if let Ok(existing) = std::fs::read_to_string(&file_path) {
                if existing != desired {
                    let _ = std::fs::write(&file_path, desired);
                }
            }
        }
        let mut inner = self.inner.lock().unwrap();
        inner.state.config_installed = installed;
        inner.state.config_path = path_str.clone();
        (installed, path_str)
    }

    pub fn install_config(&self, cs2_path: &str) -> Result<String, String> {
        if cs2_path.trim().is_empty() {
            return Err("尚未配置 CS2 安装目录".to_string());
        }
        let cfg_dir = Path::new(cs2_path).join("game").join("csgo").join("cfg");
        if !cfg_dir.exists() {
            return Err("未找到 game/csgo/cfg 目录".to_string());
        }
        let file_path = cfg_dir.join(GSI_CFG_FILENAME);
        std::fs::write(&file_path, build_gsi_config_content())
            .map_err(|e| format!("写入 GSI 配置文件失败: {e}"))?;
        let path_str = file_path.to_string_lossy().into_owned();
        let snapshot = {
            let mut inner = self.inner.lock().unwrap();
            inner.state.config_installed = true;
            inner.state.config_path = path_str.clone();
            inner.state.clone()
        };
        let _ = self.tx.send(GsiUpdate {
            state: snapshot,
            event: None,
        });
        Ok(path_str)
    }

    pub fn start_server(&self, rt: &tokio::runtime::Handle) {
        let this = self.clone();
        rt.spawn(async move {
            let listener = match TcpListener::bind(("127.0.0.1", GSI_PORT)).await {
                Ok(l) => l,
                Err(_) => return,
            };

            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    continue;
                };
                let handler = this.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::with_capacity(4096);
                    let mut tmp = [0u8; 4096];
                    let mut content_length: Option<usize> = None;
                    let mut header_end: Option<usize> = None;

                    loop {
                        let Ok(Ok(n)) =
                            tokio::time::timeout(Duration::from_secs(3), socket.read(&mut tmp))
                                .await
                        else {
                            break;
                        };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        if buf.len() > 512_000 {
                            return;
                        }
                        if header_end.is_none() {
                            if let Some(pos) = find_header_end(&buf) {
                                header_end = Some(pos);
                                let headers = String::from_utf8_lossy(&buf[..pos]);
                                for line in headers.lines() {
                                    if let Some((k, v)) = line.split_once(':') {
                                        if k.trim().eq_ignore_ascii_case("content-length") {
                                            content_length = v.trim().parse::<usize>().ok();
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(h_end) = header_end {
                            let body_len = buf.len().saturating_sub(h_end);
                            if let Some(cl) = content_length {
                                if body_len >= cl {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }

                    let is_post = buf.starts_with(b"POST ");
                    let response = if is_post {
                        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                    } else {
                        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 31\r\nConnection: close\r\n\r\n99x launcher GSI listener active"
                    };
                    let _ = socket.write_all(response.as_bytes()).await;

                    if is_post {
                        if let Some(h_end) = header_end {
                            let body_slice = &buf[h_end..];
                            if let Ok(parsed) = serde_json::from_slice::<Value>(body_slice) {
                                handler.handle_payload(&parsed);
                            }
                        }
                    }
                });
            }
        });

        // Mark disconnected if no GSI heartbeat arrives for 45 seconds
        let monitor = self.clone();
        rt.spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(10));
            loop {
                interval.tick().await;
                let now = Utc::now().timestamp_millis();
                let mut emit: Option<(GsiLiveState, Option<GsiPlayEvent>)> = None;
                {
                    let mut inner = monitor.inner.lock().unwrap();
                    if inner.state.connected && now - inner.state.last_event_at > 45_000 {
                        let ev = if !inner.last_tracked_map.is_empty() {
                            let e = GsiPlayEvent {
                                event_type: GsiEventType::MapEnd,
                                map: inner.last_tracked_map.clone(),
                                map_phase: inner.last_tracked_map_phase.clone(),
                                round_number: inner.last_tracked_round.max(0),
                                round_phase: inner.last_tracked_round_phase.clone(),
                                timestamp: now,
                            };
                            inner.last_tracked_map.clear();
                            inner.last_tracked_round = -1;
                            inner.last_tracked_round_phase.clear();
                            inner.last_tracked_map_phase.clear();
                            Some(e)
                        } else {
                            None
                        };
                        inner.state.connected = false;
                        inner.state.in_game = false;
                        inner.state.map.clear();
                        inner.state.map_phase.clear();
                        inner.state.round_number = 0;
                        inner.state.round_phase.clear();
                        inner.state.player_activity.clear();
                        emit = Some((inner.state.clone(), ev));
                    }
                }
                if let Some((state, event)) = emit {
                    let _ = monitor.tx.send(GsiUpdate { state, event });
                }
            }
        });
    }

    fn handle_payload(&self, payload: &Value) {
        let now = Utc::now().timestamp_millis();
        let raw_map = payload
            .get("map")
            .and_then(|m| m.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let map_name = raw_map.rsplit('/').next().unwrap_or(raw_map).to_string();
        let map_phase = payload
            .get("map")
            .and_then(|m| m.get("phase"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let round_number = payload
            .get("map")
            .and_then(|m| m.get("round"))
            .and_then(Value::as_i64)
            .unwrap_or(0) as i32;
        let round_phase = payload
            .get("round")
            .and_then(|r| r.get("phase"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let player_activity = payload
            .get("player")
            .and_then(|p| p.get("activity"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        let in_game = !map_name.is_empty() && map_name != "<empty>";

        let mut updates: Vec<GsiUpdate> = Vec::new();
        {
            let mut inner = self.inner.lock().unwrap();
            inner.state.connected = true;
            inner.state.in_game = in_game;
            inner.state.map = if in_game {
                map_name.clone()
            } else {
                String::new()
            };
            inner.state.map_phase = map_phase.clone();
            inner.state.round_number = round_number;
            inner.state.round_phase = round_phase.clone();
            inner.state.player_activity = player_activity;
            inner.state.last_event_at = now;

            let snapshot = inner.state.clone();
            if in_game {
                let map_changed =
                    map_name.to_lowercase() != inner.last_tracked_map.to_lowercase();
                let match_restarted = !map_changed
                    && inner.last_tracked_map_phase == "gameover"
                    && (map_phase == "live" || map_phase == "warmup");

                if map_changed || match_restarted {
                    if !inner.last_tracked_map.is_empty() {
                        let end_ev = GsiPlayEvent {
                            event_type: GsiEventType::MapEnd,
                            map: inner.last_tracked_map.clone(),
                            map_phase: inner.last_tracked_map_phase.clone(),
                            round_number: inner.last_tracked_round.max(0),
                            round_phase: inner.last_tracked_round_phase.clone(),
                            timestamp: now,
                        };
                        updates.push(GsiUpdate {
                            state: snapshot.clone(),
                            event: Some(end_ev),
                        });
                    }
                    inner.last_tracked_map = map_name.clone();
                    inner.last_tracked_round = round_number;
                    inner.last_tracked_round_phase = round_phase.clone();
                    inner.last_tracked_map_phase = map_phase.clone();
                    updates.push(GsiUpdate {
                        state: snapshot,
                        event: Some(GsiPlayEvent {
                            event_type: GsiEventType::MapStart,
                            map: map_name,
                            map_phase,
                            round_number,
                            round_phase,
                            timestamp: now,
                        }),
                    });
                } else {
                    let round_advanced = (round_number > inner.last_tracked_round
                        && inner.last_tracked_round >= 0)
                        || (round_phase == "live"
                            && (inner.last_tracked_round_phase == "freezetime"
                                || inner.last_tracked_round_phase == "over"));

                    let ev_type = if round_advanced {
                        GsiEventType::RoundIncrement
                    } else {
                        GsiEventType::Heartbeat
                    };
                    inner.last_tracked_round = round_number;
                    inner.last_tracked_round_phase = round_phase.clone();
                    inner.last_tracked_map_phase = map_phase.clone();
                    updates.push(GsiUpdate {
                        state: snapshot,
                        event: Some(GsiPlayEvent {
                            event_type: ev_type,
                            map: map_name,
                            map_phase,
                            round_number,
                            round_phase,
                            timestamp: now,
                        }),
                    });
                }
            } else if !inner.last_tracked_map.is_empty() {
                let end_ev = GsiPlayEvent {
                    event_type: GsiEventType::MapEnd,
                    map: inner.last_tracked_map.clone(),
                    map_phase: inner.last_tracked_map_phase.clone(),
                    round_number: inner.last_tracked_round.max(0),
                    round_phase: inner.last_tracked_round_phase.clone(),
                    timestamp: now,
                };
                inner.last_tracked_map.clear();
                inner.last_tracked_round = -1;
                inner.last_tracked_round_phase.clear();
                inner.last_tracked_map_phase.clear();
                updates.push(GsiUpdate {
                    state: snapshot,
                    event: Some(end_ev),
                });
            } else {
                updates.push(GsiUpdate {
                    state: snapshot,
                    event: None,
                });
            }
        }

        for u in updates {
            let _ = self.tx.send(u);
        }
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

pub fn get_gsi_config_path(cs2_path: &str) -> PathBuf {
    if cs2_path.trim().is_empty() {
        return PathBuf::new();
    }
    Path::new(cs2_path)
        .join("game")
        .join("csgo")
        .join("cfg")
        .join(GSI_CFG_FILENAME)
}

fn build_gsi_config_content() -> String {
    format!(
        "\"99x launcher Game State Integration\"\n{{\n  \"uri\" \"http://127.0.0.1:{GSI_PORT}/gsi\"\n  \"timeout\" \"5.0\"\n  \"buffer\" \"0.2\"\n  \"throttle\" \"0.5\"\n  \"heartbeat\" \"3.0\"\n  \"data\"\n  {{\n    \"provider\" \"1\"\n    \"map\" \"1\"\n    \"round\" \"1\"\n    \"player_id\" \"1\"\n  }}\n}}\n"
    )
}
