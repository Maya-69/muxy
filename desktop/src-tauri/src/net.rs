use crate::db::Database;
use crate::models::{
    now_ms, CatalogDelta, DeviceInfo, HeartbeatPayload, PairChallengeRequest, PairChallengeResponse,
    Platform, WatchProgress, DEFAULT_PORT,
};
use std::net::UdpSocket;
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const TAILSCALE_CACHE_TTL: Duration = Duration::from_secs(30);

fn tailscale_cache() -> &'static Mutex<Option<(Instant, Option<String>)>> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Option<String>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

pub fn detect_tailscale_ip() -> Option<String> {
    if let Ok(guard) = tailscale_cache().lock() {
        if let Some((at, ref cached)) = *guard {
            if at.elapsed() < TAILSCALE_CACHE_TTL {
                return cached.clone();
            }
        }
    }

    let mut cmd = Command::new("tailscale");
    cmd.args(["ip", "-4"]);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

    let result = cmd.output().ok().and_then(|out| {
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && line.contains('.'))
            .map(str::to_string)
    });

    if let Ok(mut guard) = tailscale_cache().lock() {
        *guard = Some((Instant::now(), result.clone()));
    }
    result
}

/// Returns true for real RFC1918 private LAN IPv4 addresses (excludes loopback, link-local,
/// Tailscale CGNAT 100.64.0.0/10, and benchmark/TUN fake-IP ranges like 198.18.0.0/15).
pub fn is_real_lan_ipv4(ip: &str) -> bool {
    let mut parts = ip.trim().split('.');
    let (Some(a), Some(b), Some(c), Some(d), None) = (
        parts.next().and_then(|x| x.parse::<u8>().ok()),
        parts.next().and_then(|x| x.parse::<u8>().ok()),
        parts.next().and_then(|x| x.parse::<u8>().ok()),
        parts.next().and_then(|x| x.parse::<u8>().ok()),
        parts.next(),
    ) else {
        return false;
    };
    let _ = (c, d);
    match (a, b) {
        (192, 168) => true,
        (10, _) => true,
        (172, 16..=31) => true,
        _ => false,
    }
}

fn lan_ip_rank(ip: &str) -> u8 {
    if ip.starts_with("192.168.") {
        0
    } else if ip.starts_with("10.") {
        1
    } else if ip.starts_with("172.") {
        2
    } else {
        3
    }
}

fn enumerate_interface_ipv4s() -> Vec<String> {
    let mut found = Vec::new();
    #[cfg(windows)]
    {
        let mut cmd = Command::new("ipconfig");
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        if let Ok(out) = cmd.output() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains("IPv4") {
                    if let Some((_, rhs)) = line.split_once(':') {
                        let ip = rhs.trim().trim_end_matches("(Preferred)").trim();
                        if !ip.is_empty() && !found.iter().any(|x| x == ip) {
                            found.push(ip.to_string());
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(out) = Command::new("hostname").arg("-I").output() {
            let text = String::from_utf8_lossy(&out.stdout);
            for tok in text.split_whitespace() {
                if tok.contains('.') && !found.iter().any(|x| x == tok) {
                    found.push(tok.to_string());
                }
            }
        }
    }
    found
}

pub fn detect_lan_ips() -> Vec<String> {
    let mut ips: Vec<String> = enumerate_interface_ipv4s()
        .into_iter()
        .filter(|ip| is_real_lan_ipv4(ip))
        .collect();

    // Also include the default UDP route probe if it's a real RFC1918 LAN IP
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("1.1.1.1:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                let ip = addr.ip().to_string();
                if is_real_lan_ipv4(&ip) && !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }
    }

    // Prefer typical home Wi-Fi/Ethernet subnets (192.168.x.x) first, then 10.x, then 172.16-31.x
    ips.sort_by_key(|ip| lan_ip_rank(ip));
    ips
}

pub fn local_addresses(port: u16) -> Vec<String> {
    let mut addrs = Vec::new();
    if let Some(ts) = detect_tailscale_ip() {
        addrs.push(format!("{ts}:{port}"));
    }
    for ip in detect_lan_ips() {
        let entry = format!("{ip}:{port}");
        if !addrs.contains(&entry) {
            addrs.push(entry);
        }
    }
    addrs
}

pub fn normalize_base_url(address: &str) -> String {
    let trimmed = address.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.contains(':') {
        format!("http://{trimmed}")
    } else {
        format!("http://{trimmed}:{DEFAULT_PORT}")
    }
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub async fn pair_with_remote(
    db: Arc<Database>,
    port: u16,
    target_address: &str,
    pin: &str,
) -> Result<DeviceInfo, String> {
    let identity = db.get_identity(port);
    let local_device_id = identity.device_id.clone();
    let req = PairChallengeRequest {
        pin: pin.trim().to_string(),
        peer_device_id: identity.device_id,
        peer_device_name: identity.device_name,
        peer_platform: Platform::current(),
        peer_addresses: local_addresses(port),
        peer_port: Some(port),
        peer_version: Some(env!("CARGO_PKG_VERSION").to_string()),
    };

    let base = normalize_base_url(target_address);
    let client = http_client();
    let resp = client
        .post(format!("{base}/api/v1/pair/challenge"))
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("DEVICE_OFFLINE: Could not reach {base} ({e})"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("PAIR_FAILED ({status}): {body}"));
    }

    let paired: PairChallengeResponse = resp
        .json()
        .await
        .map_err(|e| format!("PAIR_FAILED: Invalid response from peer ({e})"))?;

    let mut device = paired.device;
    let host_port = base
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .to_string();
    if !device.addresses.contains(&host_port) {
        device.addresses.insert(0, host_port);
    }
    device.online = true;
    device.last_seen_ms = now_ms();

    db.upsert_peer(&device, &paired.token)
        .map_err(|e| e.to_string())?;

    // Pull initial catalog delta right after pairing
    let _ = sync_single_peer(&client, &db, &local_device_id, &device.id, &device.addresses, &paired.token, 0).await;

    Ok(device)
}

pub async fn sync_single_peer(
    client: &reqwest::Client,
    db: &Database,
    local_device_id: &str,
    peer_id: &str,
    addresses: &[String],
    auth_token: &str,
    cursor_ms: i64,
) -> bool {
    let payload = HeartbeatPayload {
        device_id: local_device_id.to_string(),
        sent_at_ms: now_ms(),
        catalog_updated_at_ms: db.local_catalog_updated_at(local_device_id),
    };

    for addr in addresses {
        let base = normalize_base_url(addr);
        let hb = client
            .post(format!("{base}/api/v1/heartbeat"))
            .bearer_auth(auth_token)
            .json(&payload)
            .send()
            .await;

        if let Ok(resp) = hb {
            if resp.status().is_success() {
                let _ = db.set_peer_status(peer_id, true, Some(now_ms()));
                if let Ok(delta_resp) = client
                    .get(format!("{base}/api/v1/catalog?since={cursor_ms}"))
                    .bearer_auth(auth_token)
                    .send()
                    .await
                {
                    if delta_resp.status().is_success() {
                        if let Ok(delta) = delta_resp.json::<CatalogDelta>().await {
                            if !delta.items.is_empty() || !delta.deleted_ids.is_empty() {
                                let _ = db.apply_scan_changes(peer_id, &delta.items, &delta.deleted_ids);
                                let _ = db.upsert_remote_metadata_from_items(&delta.items);
                            }
                            if delta.cursor_ms > cursor_ms {
                                let _ = db.set_peer_cursor(peer_id, delta.cursor_ms);
                            }
                        }
                    }
                }
                // Sync shared TMDB API key (only if missing locally; bearer-authenticated over LAN/Tailscale)
                if crate::metadata::resolve_tmdb_api_key(db).is_none() {
                    if let Ok(key_resp) = client
                        .get(format!("{base}/api/v1/config/tmdb-key"))
                        .bearer_auth(auth_token)
                        .send()
                        .await
                    {
                        if key_resp.status().is_success() {
                            if let Ok(v) = key_resp.json::<serde_json::Value>().await {
                                if let Some(k) = v.get("tmdbApiKey").and_then(|x| x.as_str()) {
                                    let trimmed = k.trim();
                                    if !trimmed.is_empty() && trimmed != "your_tmdb_api_key_here" {
                                        let _ = db.set_meta("tmdb_api_key", trimmed);
                                    }
                                }
                            }
                        }
                    }
                }
                // Reuse peer-cached metadata/artwork keyed by canonical_key before calling external APIs
                if let Ok(meta_resp) = client
                    .get(format!("{base}/api/v1/metadata/shared"))
                    .bearer_auth(auth_token)
                    .send()
                    .await
                {
                    if meta_resp.status().is_success() {
                        if let Ok(list) = meta_resp.json::<Vec<serde_json::Value>>().await {
                            let mut rewritten = Vec::with_capacity(list.len());
                            for mut item in list {
                                if let Some(obj) = item.as_object_mut() {
                                    for field in ["posterUrl", "backdropUrl", "thumbnailUrl"] {
                                        if let Some(raw) = obj.get(field).and_then(|v| v.as_str()).map(str::to_string) {
                                            if let Some(abs) = crate::db::resolve_peer_artwork_url(
                                                Some(raw),
                                                Some(addr.as_str()),
                                                Some(auth_token),
                                            ) {
                                                obj.insert(field.into(), serde_json::Value::String(abs));
                                            }
                                        }
                                    }
                                }
                                rewritten.push(item);
                            }
                            let _ = db.apply_shared_metadata_from_peer(&rewritten);
                        }
                    }
                }
                // Sync watch progress via Last-Write-Wins
                if let Ok(local_progress) = db.all_progress() {
                    if let Ok(prog_resp) = client
                        .post(format!("{base}/api/v1/progress/sync"))
                        .bearer_auth(auth_token)
                        .json(&local_progress)
                        .send()
                        .await
                    {
                        if prog_resp.status().is_success() {
                            if let Ok(merged) = prog_resp.json::<Vec<WatchProgress>>().await {
                                let _ = db.merge_progress_lww(&merged);
                            }
                        }
                    }
                }
                return true;
            }
        }
    }

    let _ = db.mark_peer_offline_if_stale(peer_id);
    false
}

pub async fn ping_all_peers(db: Arc<Database>, port: u16) {
    let identity = db.get_identity(port);
    let peers = match db.list_peers() {
        Ok(p) => p,
        Err(_) => return,
    };
    let client = http_client();
    for peer in peers {
        let _ = sync_single_peer(
            &client,
            &db,
            &identity.device_id,
            &peer.info.id,
            &peer.info.addresses,
            &peer.auth_token,
            peer.catalog_cursor_ms,
        )
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_ranks_real_lan_ips() {
        assert!(is_real_lan_ipv4("192.168.1.42"));
        assert!(is_real_lan_ipv4("10.0.0.5"));
        assert!(is_real_lan_ipv4("172.16.4.9"));
        assert!(!is_real_lan_ipv4("172.32.0.1"));
        assert!(!is_real_lan_ipv4("100.64.0.2"));
        assert!(!is_real_lan_ipv4("198.18.0.1"));
        assert!(!is_real_lan_ipv4("127.0.0.1"));
        assert!(!is_real_lan_ipv4("169.254.1.2"));

        let mut list = vec!["172.16.0.5", "10.0.0.2", "192.168.1.9"];
        list.sort_by_key(|ip| lan_ip_rank(ip));
        assert_eq!(list, vec!["192.168.1.9", "10.0.0.2", "172.16.0.5"]);
    }
}
