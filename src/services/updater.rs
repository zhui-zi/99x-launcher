use std::time::Duration;

use reqwest::Client;
use serde_json::Value;

use crate::models::UpdateCheckResult;

pub const GITHUB_REPO_URL: &str = "https://github.com/zhui-zi/99x-launcher";
const LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/zhui-zi/99x-launcher/releases/latest";

pub fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn parse_ver(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect()
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let a = parse_ver(latest);
    let b = parse_ver(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av > bv {
            return true;
        }
        if av < bv {
            return false;
        }
    }
    false
}

pub async fn check_for_updates(client: &Client) -> UpdateCheckResult {
    let current = app_version().to_string();
    let fallback_url = format!("{GITHUB_REPO_URL}/releases");

    let req = client
        .get(LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("99x-launcher/{current}"))
        .timeout(Duration::from_secs(7))
        .send()
        .await;

    match req {
        Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
            Ok(data) => {
                let tag = data
                    .get("tag_name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim_start_matches(['v', 'V'])
                    .to_string();
                let release_url = data
                    .get("html_url")
                    .and_then(Value::as_str)
                    .unwrap_or(&fallback_url)
                    .to_string();
                let download_url = data
                    .get("assets")
                    .and_then(Value::as_array)
                    .and_then(|assets| {
                        assets.iter().find_map(|a| {
                            let name = a.get("name").and_then(Value::as_str)?;
                            if name.to_lowercase().ends_with(".exe") {
                                a.get("browser_download_url")
                                    .and_then(Value::as_str)
                                    .map(str::to_string)
                            } else {
                                None
                            }
                        })
                    })
                    .unwrap_or_else(|| release_url.clone());

                let has_update = !tag.is_empty() && is_newer_version(&tag, &current);
                UpdateCheckResult {
                    current_version: current.clone(),
                    latest_version: if tag.is_empty() { current } else { tag },
                    has_update,
                    release_url,
                    download_url,
                    release_notes: data
                        .get("body")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    published_at: data
                        .get("published_at")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    error: None,
                }
            }
            Err(e) => UpdateCheckResult {
                current_version: current.clone(),
                latest_version: current,
                has_update: false,
                release_url: fallback_url.clone(),
                download_url: fallback_url,
                release_notes: String::new(),
                published_at: String::new(),
                error: Some(e.to_string()),
            },
        },
        Ok(resp) => UpdateCheckResult {
            current_version: current.clone(),
            latest_version: current,
            has_update: false,
            release_url: fallback_url.clone(),
            download_url: fallback_url,
            release_notes: String::new(),
            published_at: String::new(),
            error: Some(format!("HTTP {}", resp.status().as_u16())),
        },
        Err(e) => UpdateCheckResult {
            current_version: current.clone(),
            latest_version: current,
            has_update: false,
            release_url: fallback_url.clone(),
            download_url: fallback_url,
            release_notes: String::new(),
            published_at: String::new(),
            error: Some(e.to_string()),
        },
    }
}
