use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use crate::models::{AutoJoinOptions, AutoJoinVerifyingState, GsiEventType, VerifyStatus};
use crate::services::a2s::query_a2s_info;
use crate::services::game::is_cs2_running;
use crate::services::gsi::{GsiService, GsiUpdate};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum AutoJoinEvent {
    Tick {
        server_id: String,
        attempts: u32,
        current_players: i32,
        max_players: i32,
        ping: i32,
        map: String,
        elapsed_ms: u64,
        online: bool,
    },
    Attempt {
        server_id: String,
        server_name: String,
        ip: String,
        port: u16,
        current_players: i32,
        max_players: i32,
        ping: i32,
        map: String,
        attempts: u32,
        join_attempt_no: u32,
        elapsed_ms: u64,
        gsi_connected: bool,
        verify_timeout_sec: u32,
    },
    Verify(Option<AutoJoinVerifyingState>),
    Resumed {
        server_id: String,
        server_name: String,
        join_attempt_no: u32,
        reason: ResumeReason,
        current_players: i32,
        max_players: i32,
        active_count: usize,
        possible_reserved_slot: bool,
    },
    Confirmed {
        server_id: String,
        server_name: String,
        ip: String,
        port: u16,
        map: String,
        join_attempt_no: u32,
        elapsed_ms: u64,
        confirmed_by_gsi: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeReason {
    GsiNotInGame,
    Cs2NotRunning,
    Manual,
}

struct ActiveSession {
    id: u64,
    options: AutoJoinOptions,
    started_at_ms: i64,
    attempts: u32,
    join_attempts: u32,
    last_players: i32,
    last_max_players: i32,
    last_map: String,
    paused: bool,
    stopped: bool,
    handles: Vec<JoinHandle<()>>,
}

struct PendingVerification {
    id: u64,
    server_id: String,
    server_name: String,
    ip: String,
    port: u16,
    target_map: String,
    target_max_players: u32,
    triggered_at_ms: i64,
    started_at_ms: i64,
    timeout_sec: u32,
    join_attempt_no: u32,
    status: VerifyStatus,
    gsi_connected: bool,
    gsi_was_in_game: bool,
    gsi_prev_map: String,
    gsi_saw_leave_previous: bool,
    current_players: i32,
    max_players: i32,
    handles: Vec<JoinHandle<()>>,
}

#[derive(Clone)]
struct RecentAttemptRecord {
    server_id: String,
    server_name: String,
    ip: String,
    port: u16,
    target_map: String,
    attempted_at_ms: i64,
    started_at_ms: i64,
    join_attempt_no: u32,
    gsi_was_in_game: bool,
    gsi_prev_map: String,
}

struct AutoJoinInner {
    session_seq: u64,
    verify_seq: u64,
    sessions: HashMap<String, ActiveSession>,
    pending: Option<PendingVerification>,
    recent_attempt: Option<RecentAttemptRecord>,
}

#[derive(Clone)]
pub struct AutoJoinService {
    inner: Arc<Mutex<AutoJoinInner>>,
    gsi: GsiService,
    rt: Handle,
    emit_fn: Arc<dyn Fn(AutoJoinEvent) + Send + Sync>,
}

impl AutoJoinService {
    pub fn new(
        gsi: GsiService,
        rt: Handle,
        emit_fn: Arc<dyn Fn(AutoJoinEvent) + Send + Sync>,
    ) -> Self {
        let svc = Self {
            inner: Arc::new(Mutex::new(AutoJoinInner {
                session_seq: 0,
                verify_seq: 0,
                sessions: HashMap::new(),
                pending: None,
                recent_attempt: None,
            })),
            gsi: gsi.clone(),
            rt: rt.clone(),
            emit_fn,
        };

        // Subscribe to GSI updates for automatic join confirmation
        let listener_svc = svc.clone();
        let mut rx = gsi.subscribe();
        rt.spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(update) => listener_svc.handle_gsi_update(update),
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        svc
    }

    pub fn start(&self, options: AutoJoinOptions) {
        let (session_id, server_id, should_spawn) = {
            let mut inner = self.inner.lock().unwrap();
            let existing = inner.sessions.remove(&options.server_id);
            let (preserved_start, preserved_attempts, preserved_joins, last_p, last_max, last_map) =
                if let Some(mut ex) = existing {
                    ex.stopped = true;
                    for h in ex.handles.drain(..) {
                        h.abort();
                    }
                    (
                        ex.started_at_ms,
                        ex.attempts,
                        ex.join_attempts,
                        ex.last_players,
                        ex.last_max_players,
                        ex.last_map,
                    )
                } else {
                    (Utc::now().timestamp_millis(), 0, 0, -1, -1, String::new())
                };

            inner.session_seq += 1;
            let sid = inner.session_seq;
            let paused = inner.pending.is_some();

            if let Some(pv) = inner.pending.as_mut() {
                if pv.server_id == options.server_id {
                    pv.target_max_players = options.target_max_players;
                }
            }

            let key = options.server_id.clone();
            inner.sessions.insert(
                key.clone(),
                ActiveSession {
                    id: sid,
                    options,
                    started_at_ms: preserved_start,
                    attempts: preserved_attempts,
                    join_attempts: preserved_joins,
                    last_players: last_p,
                    last_max_players: last_max,
                    last_map,
                    paused,
                    stopped: false,
                    handles: Vec::new(),
                },
            );
            (sid, key, !paused)
        };

        if should_spawn {
            self.schedule_session_slots(&server_id, session_id);
        }
    }

    pub fn stop(&self, server_id: Option<&str>) {
        let mut to_resume: Vec<(String, u64)> = Vec::new();
        let mut emit_null_verify = false;

        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(sid) = server_id {
                if let Some(mut session) = inner.sessions.remove(sid) {
                    session.stopped = true;
                    for h in session.handles.drain(..) {
                        h.abort();
                    }
                }
                if inner
                    .pending
                    .as_ref()
                    .map(|p| p.server_id == sid)
                    .unwrap_or(false)
                {
                    if let Some(mut pv) = inner.pending.take() {
                        for h in pv.handles.drain(..) {
                            h.abort();
                        }
                    }
                    emit_null_verify = true;
                    for (k, rem) in inner.sessions.iter_mut() {
                        if !rem.stopped {
                            rem.paused = false;
                            to_resume.push((k.clone(), rem.id));
                        }
                    }
                }
                if inner
                    .recent_attempt
                    .as_ref()
                    .map(|r| r.server_id == sid)
                    .unwrap_or(false)
                {
                    inner.recent_attempt = None;
                }
            } else {
                if let Some(mut pv) = inner.pending.take() {
                    for h in pv.handles.drain(..) {
                        h.abort();
                    }
                    emit_null_verify = true;
                }
                inner.recent_attempt = None;
                for (_, mut s) in inner.sessions.drain() {
                    s.stopped = true;
                    for h in s.handles.drain(..) {
                        h.abort();
                    }
                }
            }
        }

        if emit_null_verify {
            (self.emit_fn)(AutoJoinEvent::Verify(None));
        }
        for (k, id) in to_resume {
            self.schedule_session_slots(&k, id);
        }
    }

    pub fn confirm_success(&self) {
        let info = {
            let inner = self.inner.lock().unwrap();
            inner.pending.as_ref().map(|pv| {
                (
                    pv.server_id.clone(),
                    pv.server_name.clone(),
                    pv.ip.clone(),
                    pv.port,
                    pv.target_map.clone(),
                    pv.join_attempt_no,
                    pv.started_at_ms,
                )
            })
        };
        if let Some((sid, sname, ip, port, map, attempt_no, started_at)) = info {
            self.finalize_confirmed_join(sid, sname, ip, port, map, attempt_no, started_at, false);
        }
    }

    pub fn resume_now(&self) {
        self.resume_all_sessions(ResumeReason::Manual);
    }

    fn schedule_session_slots(&self, server_id: &str, session_id: u64) {
        let (ip, port, delay_ms, concurrency) = {
            let mut inner = self.inner.lock().unwrap();
            let Some(session) = inner.sessions.get_mut(server_id) else {
                return;
            };
            if session.stopped || session.paused || session.id != session_id {
                return;
            }
            for h in session.handles.drain(..) {
                h.abort();
            }
            (
                session.options.ip.clone(),
                session.options.port,
                session.options.poll_delay_ms.clamp(300, 10_000) as u64,
                session.options.concurrency.clamp(1, 3) as usize,
            )
        };

        let mut spawned = Vec::with_capacity(concurrency);
        for i in 0..concurrency {
            let stagger_ms = (delay_ms / concurrency as u64) * i as u64;
            let this = self.clone();
            let sid_str = server_id.to_string();
            let ip_c = ip.clone();

            let h = self.rt.spawn(async move {
                if stagger_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(stagger_ms)).await;
                }
                loop {
                    let attempt_no_opt = {
                        let mut inner = this.inner.lock().unwrap();
                        if inner.pending.is_some() {
                            None
                        } else if let Some(s) = inner.sessions.get_mut(&sid_str) {
                            if s.stopped || s.paused || s.id != session_id {
                                None
                            } else {
                                s.attempts += 1;
                                Some(s.attempts)
                            }
                        } else {
                            None
                        }
                    };

                    let Some(attempt_no) = attempt_no_opt else {
                        break;
                    };

                    let res = query_a2s_info(&ip_c, port, 1600).await;

                    let outcome = {
                        let mut inner = this.inner.lock().unwrap();
                        if inner.pending.is_some() {
                            None
                        } else if let Some(s) = inner.sessions.get_mut(&sid_str) {
                            if s.stopped || s.paused || s.id != session_id {
                                None
                            } else {
                                let elapsed_ms =
                                    (Utc::now().timestamp_millis() - s.started_at_ms).max(0) as u64;
                                if res.online {
                                    if let (Some(p), Some(mp)) = (res.players, res.max_players) {
                                        s.last_players = p as i32;
                                        s.last_max_players = mp as i32;
                                        if let Some(m) = &res.map {
                                            if !m.is_empty() {
                                                s.last_map = m.clone();
                                            }
                                        }
                                        let triggered = p <= s.options.target_max_players;
                                        Some((
                                            true,
                                            p as i32,
                                            mp as i32,
                                            res.ping,
                                            res.map.unwrap_or_default(),
                                            elapsed_ms,
                                            triggered,
                                        ))
                                    } else {
                                        Some((false, -1, -1, -1, String::new(), elapsed_ms, false))
                                    }
                                } else {
                                    Some((false, -1, -1, -1, String::new(), elapsed_ms, false))
                                }
                            }
                        } else {
                            None
                        }
                    };

                    let Some((online, players, max_players, ping, map, elapsed_ms, triggered)) =
                        outcome
                    else {
                        break;
                    };

                    (this.emit_fn)(AutoJoinEvent::Tick {
                        server_id: sid_str.clone(),
                        attempts: attempt_no,
                        current_players: players,
                        max_players,
                        ping,
                        map: map.clone(),
                        elapsed_ms,
                        online,
                    });

                    if triggered {
                        this.trigger_join_verification(
                            &sid_str,
                            players,
                            max_players,
                            ping,
                            map,
                            attempt_no,
                            elapsed_ms,
                        );
                        break;
                    }

                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
            });
            spawned.push(h);
        }

        let mut inner = self.inner.lock().unwrap();
        if let Some(s) = inner.sessions.get_mut(server_id) {
            if !s.stopped && !s.paused && s.id == session_id {
                s.handles = spawned;
                return;
            }
        }
        for h in spawned {
            h.abort();
        }
    }

    fn trigger_join_verification(
        &self,
        server_id: &str,
        current_players: i32,
        max_players: i32,
        ping: i32,
        map: String,
        attempt_no: u32,
        elapsed_ms: u64,
    ) {
        let gsi_state = self.gsi.get_state();
        let now = Utc::now().timestamp_millis();

        let (verify_id, attempt_ev, verify_state, ip, port) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.pending.is_some() {
                return;
            }

            // Pause all active polling sessions
            for s in inner.sessions.values_mut() {
                s.paused = true;
                for h in s.handles.drain(..) {
                    h.abort();
                }
            }

            let Some(session) = inner.sessions.get_mut(server_id) else {
                return;
            };
            session.join_attempts += 1;
            let join_attempt_no = session.join_attempts;
            let timeout_sec = session.options.verify_timeout_sec.clamp(8, 60);
            let target_map = if map.trim().is_empty() {
                session.last_map.trim().to_string()
            } else {
                map.trim().to_string()
            };

            let server_name = session.options.server_name.clone();
            let ip = session.options.ip.clone();
            let port = session.options.port;
            let target_max = session.options.target_max_players;
            let started_at_ms = session.started_at_ms;

            inner.verify_seq += 1;
            let vid = inner.verify_seq;

            let pv = PendingVerification {
                id: vid,
                server_id: server_id.to_string(),
                server_name: server_name.clone(),
                ip: ip.clone(),
                port,
                target_map: target_map.clone(),
                target_max_players: target_max,
                triggered_at_ms: now,
                started_at_ms,
                timeout_sec,
                join_attempt_no,
                status: VerifyStatus::Verifying,
                gsi_connected: gsi_state.connected,
                gsi_was_in_game: gsi_state.in_game,
                gsi_prev_map: gsi_state.map.trim().to_lowercase(),
                gsi_saw_leave_previous: false,
                current_players,
                max_players,
                handles: Vec::new(),
            };

            let vs = build_verify_state(&pv);
            inner.pending = Some(pv);

            let att = AutoJoinEvent::Attempt {
                server_id: server_id.to_string(),
                server_name,
                ip: ip.clone(),
                port,
                current_players,
                max_players,
                ping,
                map: target_map,
                attempts: attempt_no,
                join_attempt_no,
                elapsed_ms,
                gsi_connected: gsi_state.connected,
                verify_timeout_sec: timeout_sec,
            };

            (vid, att, vs, ip, port)
        };

        (self.emit_fn)(attempt_ev);
        (self.emit_fn)(AutoJoinEvent::Verify(Some(verify_state)));

        // Task 1: Periodic live A2S check of target server during verification
        let this_a2s = self.clone();
        let ip_a2s = ip.clone();
        let h_a2s = self.rt.spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            interval.tick().await;
            loop {
                interval.tick().await;
                let still_active = {
                    let inner = this_a2s.inner.lock().unwrap();
                    inner.pending.as_ref().map(|p| p.id == verify_id).unwrap_or(false)
                };
                if !still_active {
                    break;
                }
                let res = query_a2s_info(&ip_a2s, port, 1400).await;
                let updated = {
                    let mut inner = this_a2s.inner.lock().unwrap();
                    if let Some(pv) = inner.pending.as_mut() {
                        if pv.id == verify_id && res.online {
                            if let (Some(p), Some(mp)) = (res.players, res.max_players) {
                                pv.current_players = p as i32;
                                pv.max_players = mp as i32;
                                if let Some(m) = res.map {
                                    if !m.is_empty() {
                                        pv.target_map = m;
                                    }
                                }
                                Some(build_verify_state(pv))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(vs) = updated {
                    (this_a2s.emit_fn)(AutoJoinEvent::Verify(Some(vs)));
                }
            }
        });

        // Task 2: 1-second verification countdown and automatic resume on timeout
        let this_cd = self.clone();
        let h_cd = self.rt.spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(1));
            interval.tick().await;
            loop {
                interval.tick().await;
                let latest_gsi = this_cd.gsi.get_state();
                let step = {
                    let mut inner = this_cd.inner.lock().unwrap();
                    let Some(pv) = inner.pending.as_mut() else {
                        break;
                    };
                    if pv.id != verify_id {
                        break;
                    }
                    pv.gsi_connected = latest_gsi.connected;
                    let elapsed_sec =
                        ((Utc::now().timestamp_millis() - pv.triggered_at_ms) / 1000).max(0) as u32;
                    if elapsed_sec < pv.timeout_sec {
                        (false, Some(build_verify_state(pv)))
                    } else {
                        (true, None)
                    }
                };

                if let Some(vs) = step.1 {
                    (this_cd.emit_fn)(AutoJoinEvent::Verify(Some(vs)));
                    continue;
                }

                // Timeout reached
                if latest_gsi.connected {
                    this_cd.resume_all_sessions(ResumeReason::GsiNotInGame);
                    break;
                }

                let cs2_active = tokio::task::spawn_blocking(is_cs2_running)
                    .await
                    .unwrap_or(false);
                let still_same = {
                    let inner = this_cd.inner.lock().unwrap();
                    inner.pending.as_ref().map(|p| p.id == verify_id).unwrap_or(false)
                };
                if !still_same {
                    break;
                }

                if !cs2_active {
                    this_cd.resume_all_sessions(ResumeReason::Cs2NotRunning);
                    break;
                }

                let awaiting_vs = {
                    let mut inner = this_cd.inner.lock().unwrap();
                    if let Some(pv) = inner.pending.as_mut() {
                        if pv.id == verify_id {
                            pv.status = VerifyStatus::AwaitingConfirm;
                            Some(build_verify_state(pv))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(vs) = awaiting_vs {
                    (this_cd.emit_fn)(AutoJoinEvent::Verify(Some(vs)));
                }
                break;
            }
        });

        let mut inner = self.inner.lock().unwrap();
        if let Some(pv) = inner.pending.as_mut() {
            if pv.id == verify_id {
                pv.handles = vec![h_a2s, h_cd];
                return;
            }
        }
        h_a2s.abort();
        h_cd.abort();
    }

    fn resume_all_sessions(&self, reason: ResumeReason) {
        let (event, to_schedule) = {
            let mut inner = self.inner.lock().unwrap();
            let Some(mut pv) = inner.pending.take() else {
                return;
            };
            for h in pv.handles.drain(..) {
                h.abort();
            }

            let possible_reserved_slot = inner
                .sessions
                .get(&pv.server_id)
                .map(|s| {
                    s.join_attempts >= 3
                        && pv.current_players >= 0
                        && pv.current_players <= pv.target_max_players as i32
                })
                .unwrap_or(false);

            inner.recent_attempt = Some(RecentAttemptRecord {
                server_id: pv.server_id.clone(),
                server_name: pv.server_name.clone(),
                ip: pv.ip.clone(),
                port: pv.port,
                target_map: pv.target_map.clone(),
                attempted_at_ms: pv.triggered_at_ms,
                started_at_ms: pv.started_at_ms,
                join_attempt_no: pv.join_attempt_no,
                gsi_was_in_game: pv.gsi_was_in_game,
                gsi_prev_map: pv.gsi_prev_map.clone(),
            });

            let mut sched = Vec::new();
            for (k, s) in inner.sessions.iter_mut() {
                if !s.stopped {
                    s.paused = false;
                    sched.push((k.clone(), s.id));
                }
            }

            let ev = AutoJoinEvent::Resumed {
                server_id: pv.server_id,
                server_name: pv.server_name,
                join_attempt_no: pv.join_attempt_no,
                reason,
                current_players: pv.current_players,
                max_players: pv.max_players,
                active_count: inner.sessions.len(),
                possible_reserved_slot,
            };
            (ev, sched)
        };

        (self.emit_fn)(AutoJoinEvent::Verify(None));
        for (k, id) in to_schedule {
            self.schedule_session_slots(&k, id);
        }
        (self.emit_fn)(event);
    }

    fn finalize_confirmed_join(
        &self,
        server_id: String,
        server_name: String,
        ip: String,
        port: u16,
        map: String,
        join_attempt_no: u32,
        started_at_ms: i64,
        confirmed_by_gsi: bool,
    ) {
        self.stop(None);
        let elapsed_ms = (Utc::now().timestamp_millis() - started_at_ms).max(0) as u64;
        (self.emit_fn)(AutoJoinEvent::Confirmed {
            server_id,
            server_name,
            ip,
            port,
            map,
            join_attempt_no,
            elapsed_ms,
            confirmed_by_gsi,
        });
    }

    fn handle_gsi_update(&self, update: GsiUpdate) {
        let state = update.state;
        let event = update.event;
        let current_map_lower = state.map.trim().to_lowercase();

        enum Action {
            None,
            EmitVerify(AutoJoinVerifyingState),
            Confirm {
                server_id: String,
                server_name: String,
                ip: String,
                port: u16,
                map: String,
                join_attempt_no: u32,
                started_at_ms: i64,
            },
        }

        let action = {
            let mut inner = self.inner.lock().unwrap();
            if let Some(pv) = inner.pending.as_mut() {
                pv.gsi_connected = state.connected;
                if pv.gsi_was_in_game && !state.in_game {
                    pv.gsi_saw_leave_previous = true;
                }
                let target_lower = pv.target_map.to_lowercase();
                let entered_via_map_start = event
                    .as_ref()
                    .map(|e| e.event_type == GsiEventType::MapStart && !state.map.is_empty())
                    .unwrap_or(false);
                let transitioned_into_game =
                    !pv.gsi_was_in_game && state.in_game && !state.map.is_empty();
                let switched_to_target = pv.gsi_was_in_game
                    && state.in_game
                    && !target_lower.is_empty()
                    && current_map_lower == target_lower
                    && (pv.gsi_prev_map != target_lower || pv.gsi_saw_leave_previous);

                if entered_via_map_start || transitioned_into_game || switched_to_target {
                    Action::Confirm {
                        server_id: pv.server_id.clone(),
                        server_name: pv.server_name.clone(),
                        ip: pv.ip.clone(),
                        port: pv.port,
                        map: if state.map.is_empty() {
                            pv.target_map.clone()
                        } else {
                            state.map.clone()
                        },
                        join_attempt_no: pv.join_attempt_no,
                        started_at_ms: pv.started_at_ms,
                    }
                } else {
                    Action::EmitVerify(build_verify_state(pv))
                }
            } else if !inner.sessions.is_empty() {
                let now = Utc::now().timestamp_millis();
                if let Some(ra) = inner.recent_attempt.as_ref() {
                    if now - ra.attempted_at_ms < 120_000 {
                        let target_lower = ra.target_map.to_lowercase();
                        let is_map_start = event
                            .as_ref()
                            .map(|e| e.event_type == GsiEventType::MapStart && !state.map.is_empty())
                            .unwrap_or(false);
                        let matches_target = !target_lower.is_empty()
                            && current_map_lower == target_lower
                            && ra.gsi_prev_map != target_lower;
                        let newly_in_game =
                            !ra.gsi_was_in_game && state.in_game && !state.map.is_empty();

                        if (is_map_start && (matches_target || newly_in_game))
                            || (newly_in_game && matches_target)
                        {
                            Action::Confirm {
                                server_id: ra.server_id.clone(),
                                server_name: ra.server_name.clone(),
                                ip: ra.ip.clone(),
                                port: ra.port,
                                map: if state.map.is_empty() {
                                    ra.target_map.clone()
                                } else {
                                    state.map.clone()
                                },
                                join_attempt_no: ra.join_attempt_no,
                                started_at_ms: ra.started_at_ms,
                            }
                        } else {
                            Action::None
                        }
                    } else {
                        Action::None
                    }
                } else {
                    Action::None
                }
            } else {
                Action::None
            }
        };

        match action {
            Action::None => {}
            Action::EmitVerify(vs) => (self.emit_fn)(AutoJoinEvent::Verify(Some(vs))),
            Action::Confirm {
                server_id,
                server_name,
                ip,
                port,
                map,
                join_attempt_no,
                started_at_ms,
            } => {
                self.finalize_confirmed_join(
                    server_id,
                    server_name,
                    ip,
                    port,
                    map,
                    join_attempt_no,
                    started_at_ms,
                    true,
                );
            }
        }
    }
}

fn build_verify_state(pv: &PendingVerification) -> AutoJoinVerifyingState {
    let elapsed_sec = ((Utc::now().timestamp_millis() - pv.triggered_at_ms) / 1000).max(0) as u32;
    let remaining_sec = if pv.status == VerifyStatus::AwaitingConfirm {
        0
    } else {
        pv.timeout_sec.saturating_sub(elapsed_sec)
    };
    AutoJoinVerifyingState {
        server_id: pv.server_id.clone(),
        server_name: pv.server_name.clone(),
        ip: pv.ip.clone(),
        port: pv.port,
        target_map: pv.target_map.clone(),
        join_attempt_no: pv.join_attempt_no,
        gsi_connected: pv.gsi_connected,
        remaining_sec,
        total_sec: pv.timeout_sec,
        status: pv.status,
        current_players: pv.current_players,
        max_players: pv.max_players,
    }
}
