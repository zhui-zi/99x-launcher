use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::sync::Semaphore;
use tokio::time::timeout;

use crate::models::{A2SInfoResult, A2SPlayer, A2SPlayersResult};

const A2S_INFO_REQUEST: &[u8] = b"\xff\xff\xff\xffTSource Engine Query\0";
const A2S_PLAYERS_INITIAL: &[u8] = &[0xff, 0xff, 0xff, 0xff, 0x55, 0xff, 0xff, 0xff, 0xff];

fn read_cstring(buf: &[u8], offset: usize) -> (String, usize) {
    if offset >= buf.len() {
        return (String::new(), buf.len());
    }
    match buf[offset..].iter().position(|&b| b == 0) {
        Some(rel) => {
            let end = offset + rel;
            let s = String::from_utf8_lossy(&buf[offset..end]).into_owned();
            (s, end + 1)
        }
        None => (
            String::from_utf8_lossy(&buf[offset..]).into_owned(),
            buf.len(),
        ),
    }
}

fn parse_a2s_info(buf: &[u8], ip: &str, port: u16, ping: i32) -> A2SInfoResult {
    if buf.len() < 7 || buf[4] != 0x49 {
        return A2SInfoResult {
            online: false,
            ip: ip.to_string(),
            port,
            ping: -1,
            error: Some("Invalid A2S_INFO header".to_string()),
            ..Default::default()
        };
    }

    let mut offset = 6; // skip 4-byte header + 0x49 + protocol byte
    let (name, o1) = read_cstring(buf, offset);
    offset = o1;
    let (map, o2) = read_cstring(buf, offset);
    offset = o2;
    let (folder, o3) = read_cstring(buf, offset);
    offset = o3;
    let (game, o4) = read_cstring(buf, offset);
    offset = o4;

    if offset + 9 > buf.len() {
        return A2SInfoResult {
            online: true,
            ip: ip.to_string(),
            port,
            ping,
            name: Some(name),
            map: Some(map),
            folder: Some(folder),
            game: Some(game),
            ..Default::default()
        };
    }

    let app_id = u16::from_le_bytes([buf[offset], buf[offset + 1]]);
    offset += 2;
    let players = buf[offset] as u32;
    offset += 1;
    let max_players = buf[offset] as u32;
    offset += 1;
    let bots = buf[offset] as u32;
    offset += 1;
    offset += 2; // serverType + environment
    let visibility = buf[offset];
    offset += 1;
    let vac = buf[offset] == 1;
    offset += 1;
    let (version, o5) = read_cstring(buf, offset);
    offset = o5;

    let mut keywords = String::new();
    if offset < buf.len() {
        let edf = buf[offset];
        offset += 1;
        if (edf & 0x80) != 0 {
            offset = offset.saturating_add(2);
        }
        if (edf & 0x10) != 0 {
            offset = offset.saturating_add(8);
        }
        if (edf & 0x40) != 0 {
            offset = offset.saturating_add(2);
            let (_, next_o) = read_cstring(buf, offset);
            offset = next_o;
        }
        if (edf & 0x20) != 0 && offset < buf.len() {
            let (kw, _) = read_cstring(buf, offset);
            keywords = kw;
        }
    }

    A2SInfoResult {
        online: true,
        ip: ip.to_string(),
        port,
        ping,
        name: Some(name),
        map: Some(map),
        folder: Some(folder),
        game: Some(game),
        app_id: Some(app_id),
        players: Some(players),
        max_players: Some(max_players),
        bots: Some(bots),
        vac: Some(vac),
        password: Some(visibility == 1),
        version: Some(version),
        keywords: if keywords.is_empty() {
            None
        } else {
            Some(keywords)
        },
        error: None,
    }
}

pub async fn query_a2s_info(ip: &str, port: u16, timeout_ms: u64) -> A2SInfoResult {
    let fail = |msg: String| A2SInfoResult {
        online: false,
        ip: ip.to_string(),
        port,
        ping: -1,
        error: Some(msg),
        ..Default::default()
    };

    let socket = match UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(e) => return fail(e.to_string()),
    };

    let target = format!("{ip}:{port}");
    if let Err(e) = socket.connect(&target).await {
        return fail(e.to_string());
    }

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut sent_at = Instant::now();
    if let Err(e) = socket.send(A2S_INFO_REQUEST).await {
        return fail(e.to_string());
    }

    let mut buf = [0u8; 4096];
    let mut challenge_sent = false;

    loop {
        let now = Instant::now();
        if now >= deadline {
            return fail("Timeout".to_string());
        }
        let rem = deadline - now;
        match timeout(rem, socket.recv(&mut buf)).await {
            Ok(Ok(n)) => {
                if n < 5 {
                    continue;
                }
                let header = buf[4];
                if header == 0x41 && n >= 9 && !challenge_sent {
                    challenge_sent = true;
                    let mut packet = Vec::with_capacity(A2S_INFO_REQUEST.len() + 4);
                    packet.extend_from_slice(A2S_INFO_REQUEST);
                    packet.extend_from_slice(&buf[5..9]);
                    sent_at = Instant::now();
                    if let Err(e) = socket.send(&packet).await {
                        return fail(e.to_string());
                    }
                    continue;
                }
                if header == 0x49 {
                    let ping = sent_at.elapsed().as_millis().max(1) as i32;
                    return parse_a2s_info(&buf[..n], ip, port, ping);
                }
            }
            Ok(Err(e)) => return fail(e.to_string()),
            Err(_) => return fail("Timeout".to_string()),
        }
    }
}

pub async fn query_a2s_players(ip: &str, port: u16, timeout_ms: u64) -> A2SPlayersResult {
    let fail = |msg: String| A2SPlayersResult {
        online: false,
        players: Vec::new(),
        error: Some(msg),
    };

    let socket = match UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(e) => return fail(e.to_string()),
    };

    let target = format!("{ip}:{port}");
    if let Err(e) = socket.connect(&target).await {
        return fail(e.to_string());
    }

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    if let Err(e) = socket.send(A2S_PLAYERS_INITIAL).await {
        return fail(e.to_string());
    }

    let mut buf = [0u8; 8192];
    let mut challenge_sent = false;

    loop {
        let now = Instant::now();
        if now >= deadline {
            return fail("Timeout".to_string());
        }
        let rem = deadline - now;
        match timeout(rem, socket.recv(&mut buf)).await {
            Ok(Ok(n)) => {
                if n < 5 {
                    continue;
                }
                let header = buf[4];
                if header == 0x41 && n >= 9 && !challenge_sent {
                    challenge_sent = true;
                    let mut packet = Vec::with_capacity(9);
                    packet.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x55]);
                    packet.extend_from_slice(&buf[5..9]);
                    if let Err(e) = socket.send(&packet).await {
                        return fail(e.to_string());
                    }
                    continue;
                }
                if header == 0x44 && n >= 6 {
                    let count = buf[5] as usize;
                    let mut players = Vec::with_capacity(count);
                    let mut offset = 6;
                    for i in 0..count {
                        if offset >= n {
                            break;
                        }
                        let index = buf[offset];
                        offset += 1;
                        let (raw_name, next_o) = read_cstring(&buf[..n], offset);
                        offset = next_o;
                        if offset + 8 > n {
                            break;
                        }
                        let score = i32::from_le_bytes([
                            buf[offset],
                            buf[offset + 1],
                            buf[offset + 2],
                            buf[offset + 3],
                        ]);
                        offset += 4;
                        let duration = f32::from_le_bytes([
                            buf[offset],
                            buf[offset + 1],
                            buf[offset + 2],
                            buf[offset + 3],
                        ]);
                        offset += 4;
                        let trimmed = raw_name.trim();
                        players.push(A2SPlayer {
                            index,
                            name: if trimmed.is_empty() {
                                format!("Player #{}", i + 1)
                            } else {
                                trimmed.to_string()
                            },
                            score,
                            duration: duration.max(0.0).round() as u32,
                        });
                    }
                    return A2SPlayersResult {
                        online: true,
                        players,
                        error: None,
                    };
                }
            }
            Ok(Err(e)) => return fail(e.to_string()),
            Err(_) => return fail("Timeout".to_string()),
        }
    }
}

pub async fn query_servers_batch(
    targets: Vec<(String, u16)>,
    concurrency: usize,
    timeout_ms: u64,
) -> HashMap<String, A2SInfoResult> {
    let sem = Arc::new(Semaphore::new(concurrency.max(1)));
    let mut handles = Vec::with_capacity(targets.len());

    for (ip, port) in targets {
        let permit_sem = Arc::clone(&sem);
        handles.push(tokio::spawn(async move {
            let _permit = permit_sem.acquire_owned().await.ok();
            let key = format!("{ip}:{port}");
            let res = query_a2s_info(&ip, port, timeout_ms).await;
            (key, res)
        }));
    }

    let mut out = HashMap::with_capacity(handles.len());
    for h in handles {
        if let Ok((k, v)) = h.await {
            out.insert(k, v);
        }
    }
    out
}
