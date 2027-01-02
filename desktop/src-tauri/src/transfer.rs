use crate::aria2::Aria2Daemon;
use crate::db::Database;
use crate::models::{
    now_ms, FolderCategory, MediaItem, TransferChunk, TransferJob, TransferManifest,
    TransferProgressReport, TransferStatus,
};
use crate::net::normalize_base_url;
use crate::scanner::{compute_fast_hash, stable_item_id};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

pub const DEFAULT_CHUNK_SIZE: usize = 4 * 1024 * 1024; // 4 MiB
pub const MIN_CHUNK_SIZE: usize = 64 * 1024; // 64 KiB
pub const MAX_CHUNK_SIZE: usize = 16 * 1024 * 1024; // 16 MiB
pub const MANIFEST_HASH_MAX_BYTES: u64 = 512 * 1024 * 1024;

pub fn clamp_chunk_size(requested: Option<usize>) -> usize {
    requested
        .unwrap_or(DEFAULT_CHUNK_SIZE)
        .clamp(MIN_CHUNK_SIZE, MAX_CHUNK_SIZE)
}

/// Adaptive stream concurrency: fewer connections on local LAN, more over Tailscale/WAN.
pub fn adaptive_concurrency(address: &str) -> usize {
    let host = address
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");

    let is_lan = host.starts_with("192.168.")
        || host.starts_with("10.")
        || host.starts_with("127.")
        || host == "localhost"
        || is_rfc1918_172(host);

    if is_lan {
        2
    } else {
        4
    }
}

fn is_rfc1918_172(host: &str) -> bool {
    let mut parts = host.split('.');
    if let (Some("172"), Some(second)) = (parts.next(), parts.next()) {
        if let Ok(octet) = second.parse::<u8>() {
            return (16..=31).contains(&octet);
        }
    }
    false
}

pub fn sanitize_file_name(raw: &str) -> String {
    let base = raw
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or("download.bin")
        .trim()
        .to_string();
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim_matches([' ', '.']);
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn unique_dest_path(download_dir: &Path, file_name: &str) -> PathBuf {
    let safe = sanitize_file_name(file_name);
    let candidate = download_dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    for idx in 1..1000 {
        let next = if ext.is_empty() {
            format!("{stem} ({idx})")
        } else {
            format!("{stem} ({idx}).{ext}")
        };
        let p = download_dir.join(next);
        if !p.exists() {
            return p;
        }
    }
    download_dir.join(format!("{}-{safe}", Uuid::new_v4().simple()))
}

pub fn plan_chunks(total_bytes: u64, chunk_size: usize) -> Vec<TransferChunk> {
    if total_bytes == 0 {
        return Vec::new();
    }
    let cs = chunk_size.max(1) as u64;
    let mut chunks = Vec::new();
    let mut offset = 0u64;
    let mut index = 0usize;
    while offset < total_bytes {
        let len = cs.min(total_bytes - offset);
        chunks.push(TransferChunk {
            index,
            offset,
            length: len,
            blake3: None,
        });
        offset += len;
        index += 1;
    }
    chunks
}

pub fn build_manifest(
    item_id: &str,
    file_name: &str,
    file_path: &Path,
    fast_hash: &str,
    requested_chunk_size: Option<usize>,
    force_hashes: Option<bool>,
) -> std::io::Result<TransferManifest> {
    let meta = std::fs::metadata(file_path)?;
    let total_bytes = meta.len();
    let chunk_size = clamp_chunk_size(requested_chunk_size);
    let mut chunks = plan_chunks(total_bytes, chunk_size);
    let compute_hashes = force_hashes.unwrap_or(total_bytes <= MANIFEST_HASH_MAX_BYTES);

    let mut full_blake3 = None;
    if compute_hashes && total_bytes > 0 {
        let mut file = File::open(file_path)?;
        let mut full_hasher = blake3::Hasher::new();
        let mut read_buf = vec![0u8; 256 * 1024];

        for chunk in &mut chunks {
            let mut chunk_hasher = blake3::Hasher::new();
            let mut remaining = chunk.length as usize;
            while remaining > 0 {
                let to_read = remaining.min(read_buf.len());
                let n = std::io::Read::read(&mut file, &mut read_buf[..to_read])?;
                if n == 0 {
                    break;
                }
                chunk_hasher.update(&read_buf[..n]);
                full_hasher.update(&read_buf[..n]);
                remaining -= n;
            }
            chunk.blake3 = Some(chunk_hasher.finalize().to_hex().to_string());
        }
        full_blake3 = Some(full_hasher.finalize().to_hex().to_string());
    }

    Ok(TransferManifest {
        item_id: item_id.to_string(),
        file_name: sanitize_file_name(file_name),
        total_bytes,
        chunk_size,
        fast_hash: fast_hash.to_string(),
        full_blake3,
        chunks,
    })
}

pub struct TransferManager {
    pub aria2: Arc<Aria2Daemon>,
    report_client: reqwest::Client,
}

impl TransferManager {
    pub fn new(app_data_dir: &Path) -> Self {
        let report_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            aria2: Arc::new(Aria2Daemon::new(app_data_dir)),
            report_client,
        }
    }

    pub fn list_all_transfers(&self, db: &Database) -> Result<Vec<TransferJob>, String> {
        db.list_transfer_jobs().map_err(|e| e.to_string())
    }

    pub async fn report_to_peer(&self, db: &Database, job: &TransferJob) {
        if job.direction != "download" {
            return;
        }
        let Ok(Some(peer)) = db.find_peer_by_id(&job.peer_id) else {
            return;
        };
        let payload = TransferProgressReport {
            transfer_id: job.id.clone(),
            item_id: job.item_id.clone(),
            title: job.title.clone(),
            file_name: job.file_name.clone(),
            total_bytes: job.total_bytes,
            transferred_bytes: job.downloaded_bytes,
            speed_bps: job.speed_bps,
            eta_seconds: job.eta_seconds,
            status: job.status,
            concurrency: job.concurrency,
        };
        for addr in &peer.info.addresses {
            let base = normalize_base_url(addr);
            if let Ok(resp) = self
                .report_client
                .post(format!("{base}/api/v1/transfers/report"))
                .bearer_auth(&peer.auth_token)
                .json(&payload)
                .send()
                .await
            {
                if resp.status().is_success() {
                    break;
                }
            }
        }
    }

    pub async fn find_reachable_base(&self, peer_addresses: &[String]) -> Result<String, String> {
        if peer_addresses.is_empty() {
            return Err("DEVICE_OFFLINE: No reachable address for peer.".into());
        }
        let mut last_err = String::new();
        for addr in peer_addresses {
            let base = normalize_base_url(addr);
            match self
                .report_client
                .get(format!("{base}/api/v1/health"))
                .timeout(Duration::from_secs(4))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => return Ok(base),
                Ok(r) => last_err = format!("{base} returned HTTP {}", r.status()),
                Err(e) => {
                    let reason = if e.is_timeout() {
                        "timed out"
                    } else if e.is_connect() {
                        "connection refused"
                    } else {
                        "unreachable"
                    };
                    last_err = format!("{base} ({reason})");
                }
            }
        }
        Err(format!(
            "DEVICE_OFFLINE: Could not reach peer at {last_err}. Open Muxy on that device so Host Service is live."
        ))
    }

    pub async fn enqueue(
        &self,
        db: Arc<Database>,
        port: u16,
        item_id: &str,
        peer_id: &str,
    ) -> Result<TransferJob, String> {
        let identity = db.get_identity(port);
        if peer_id == identity.device_id {
            return Err("This item is already stored on this device.".into());
        }
        let peer = db
            .find_peer_by_id(peer_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "DEVICE_OFFLINE: Remote device is not paired.".to_string())?;
        if !peer.info.online {
            return Err(format!("DEVICE_OFFLINE: {} is currently offline.", peer.info.name));
        }

        let entry = db
            .merged_catalog(&identity)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|e| e.item.id == item_id && e.device_id == peer_id)
            .ok_or_else(|| "ITEM_NOT_FOUND: Item not found in peer catalog.".to_string())?;

        let base = self.find_reachable_base(&peer.info.addresses).await?;

        let download_dir = PathBuf::from(&identity.download_dir);
        std::fs::create_dir_all(&download_dir)
            .map_err(|e| format!("STORAGE_ERROR: Could not create download folder: {e}"))?;

        let raw_name = entry
            .item
            .relative_path
            .replace('\\', "/")
            .rsplit('/')
            .next()
            .unwrap_or(&entry.item.title)
            .to_string();
        let file_name = sanitize_file_name(&raw_name);
        let dest_path = unique_dest_path(&download_dir, &file_name);
        let final_name = dest_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&file_name)
            .to_string();

        let job_id = format!("tx-{}", &Uuid::new_v4().simple().to_string()[..12]);
        let adv = db.get_advanced_settings();
        let concurrency = if adv.transfer_streams > 0 {
            adv.transfer_streams.clamp(1, 16) as usize
        } else {
            adaptive_concurrency(&base)
        };
        let stream_url = format!("{base}/api/v1/stream/{}", entry.item.id);
        let gid = self
            .aria2
            .add_uri(
                &stream_url,
                &peer.auth_token,
                &download_dir.to_string_lossy(),
                &final_name,
                concurrency,
                false,
            )
            .await?;

        let now = now_ms();
        let job = TransferJob {
            id: job_id,
            item_id: entry.item.id,
            canonical_key: entry.item.canonical_key,
            peer_id: peer.info.id,
            peer_name: peer.info.name,
            file_name: final_name,
            title: entry.item.title,
            category: entry.item.category,
            dest_path: dest_path.to_string_lossy().to_string(),
            part_path: format!("{}.aria2", dest_path.to_string_lossy()),
            total_bytes: entry.item.size_bytes.max(0) as u64,
            chunk_size: DEFAULT_CHUNK_SIZE,
            total_chunks: 0,
            completed_chunks: 0,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            status: TransferStatus::Running,
            error: None,
            created_at_ms: now,
            updated_at_ms: now,
            concurrency,
            expected_fast_hash: entry.item.fast_hash,
            direction: "download".into(),
            aria2_gid: Some(gid),
        };
        db.insert_transfer_job(&job).map_err(|e| e.to_string())?;
        self.report_to_peer(&db, &job).await;
        Ok(job)
    }

    pub async fn pause(&self, db: &Database, job_id: &str) -> Result<(), String> {
        let Some(job) = db.get_transfer_job(job_id).map_err(|e| e.to_string())? else {
            return Err("Transfer not found.".into());
        };
        if let Some(ref gid) = job.aria2_gid {
            let _ = self.aria2.pause(gid).await;
        }
        db.update_transfer_snapshot(
            job_id,
            TransferStatus::Paused,
            job.downloaded_bytes,
            job.total_bytes,
            0,
            None,
            None,
        )
        .map_err(|e| e.to_string())?;
        if let Ok(Some(updated)) = db.get_transfer_job(job_id) {
            self.report_to_peer(db, &updated).await;
        }
        Ok(())
    }

    pub async fn resume(&self, db: &Database, job_id: &str) -> Result<(), String> {
        let Some(job) = db.get_transfer_job(job_id).map_err(|e| e.to_string())? else {
            return Err("Transfer not found.".into());
        };
        if job.direction != "download" {
            return Err("Only downloads can be resumed from this device.".into());
        }
        if matches!(job.status, TransferStatus::Completed | TransferStatus::Cancelled) {
            return Err("Completed or cancelled transfers cannot be resumed.".into());
        }

        // First try instant aria2.unpause if the GID is still active in aria2c's session
        if let Some(ref gid) = job.aria2_gid {
            if self.aria2.unpause(gid).await.is_ok() {
                db.update_transfer_status(job_id, TransferStatus::Running, None)
                    .map_err(|e| e.to_string())?;
                if let Ok(Some(updated)) = db.get_transfer_job(job_id) {
                    self.report_to_peer(db, &updated).await;
                }
                return Ok(());
            }
        }

        // Otherwise re-attach to the exact existing file + `.aria2` control file with --continue=true
        let peer = db
            .find_peer_by_id(&job.peer_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "DEVICE_OFFLINE: Peer is no longer paired.".to_string())?;
        let base = self.find_reachable_base(&peer.info.addresses).await?;
        let dest_path = PathBuf::from(&job.dest_path);
        let dir = dest_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".into());
        let stream_url = format!("{base}/api/v1/stream/{}", job.item_id);
        let new_gid = self
            .aria2
            .add_uri(
                &stream_url,
                &peer.auth_token,
                &dir,
                &job.file_name,
                job.concurrency,
                false,
            )
            .await?;

        db.set_transfer_aria2_gid(job_id, &new_gid)
            .map_err(|e| e.to_string())?;
        db.update_transfer_status(job_id, TransferStatus::Running, None)
            .map_err(|e| e.to_string())?;
        if let Ok(Some(updated)) = db.get_transfer_job(job_id) {
            self.report_to_peer(db, &updated).await;
        }
        Ok(())
    }

    pub async fn cancel(&self, db: &Database, job_id: &str) -> Result<(), String> {
        let Some(job) = db.get_transfer_job(job_id).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        if let Some(ref gid) = job.aria2_gid {
            let _ = self.aria2.remove(gid).await;
        }
        if job.direction == "download" && job.status != TransferStatus::Completed {
            let _ = std::fs::remove_file(&job.dest_path);
            let _ = std::fs::remove_file(format!("{}.aria2", job.dest_path));
        }
        db.update_transfer_snapshot(
            job_id,
            TransferStatus::Cancelled,
            job.downloaded_bytes,
            job.total_bytes,
            0,
            None,
            None,
        )
        .map_err(|e| e.to_string())?;
        if let Ok(Some(updated)) = db.get_transfer_job(job_id) {
            self.report_to_peer(db, &updated).await;
        }
        Ok(())
    }

    pub async fn remove(&self, db: &Database, job_id: &str) -> Result<(), String> {
        if let Ok(Some(job)) = db.get_transfer_job(job_id) {
            if job.direction == "download" {
                if let Some(ref gid) = job.aria2_gid {
                    let _ = self.aria2.remove(gid).await;
                }
                if job.status != TransferStatus::Completed {
                    let _ = std::fs::remove_file(&job.dest_path);
                    let _ = std::fs::remove_file(format!("{}.aria2", job.dest_path));
                }
            }
        }
        db.delete_transfer_job(job_id).map_err(|e| e.to_string())
    }

    /// Background poller: syncs exact byte progress from `aria2c` into SQLite and sender peer.
    pub async fn sync_once(&self, db: &Database, port: u16) {
        let Ok(jobs) = db.list_transfer_jobs() else { return };
        for job in jobs {
            if job.direction != "download" {
                continue;
            }
            if matches!(
                job.status,
                TransferStatus::Completed | TransferStatus::Cancelled | TransferStatus::Failed
            ) {
                continue;
            }
            let Some(ref gid) = job.aria2_gid else { continue };
            let Ok(st) = self.aria2.tell_status(gid).await else { continue };

            let new_status = match st.status.as_str() {
                "active" | "waiting" => TransferStatus::Running,
                "paused" => TransferStatus::Paused,
                "complete" => TransferStatus::Completed,
                "removed" => TransferStatus::Cancelled,
                _ => TransferStatus::Failed,
            };

            let total = if st.total_length > 0 { st.total_length } else { job.total_bytes };
            let done = st.completed_length.min(total.max(st.completed_length));
            let speed = if new_status == TransferStatus::Running { st.download_speed } else { 0 };
            let eta = if speed > 0 && total > done {
                Some(((total - done) as f64 / speed as f64).ceil() as u64)
            } else if new_status == TransferStatus::Completed {
                Some(0)
            } else {
                None
            };

            let err = if new_status == TransferStatus::Failed {
                st.error_message.as_deref().or(Some("Transfer failed"))
            } else {
                None
            };

            let _ = db.update_transfer_snapshot(&job.id, new_status, done, total, speed, eta, err);

            if new_status == TransferStatus::Completed && job.status != TransferStatus::Completed {
                let dest = PathBuf::from(&job.dest_path);
                if dest.is_file() {
                    let _ = index_downloaded_file(db, port, &dest, job.category, &job.title, &job.canonical_key);
                }
            }

            if new_status != job.status || new_status == TransferStatus::Running {
                if let Ok(Some(updated)) = db.get_transfer_job(&job.id) {
                    self.report_to_peer(db, &updated).await;
                }
            }
        }
    }
}

fn index_downloaded_file(
    db: &Database,
    port: u16,
    dest_path: &Path,
    category: FolderCategory,
    title: &str,
    canonical_key: &str,
) -> Result<(), String> {
    let identity = db.get_identity(port);
    let download_dir = PathBuf::from(&identity.download_dir);
    let folder = db
        .add_folder("Downloads (muxy)", &download_dir.to_string_lossy(), category)
        .map_err(|e| e.to_string())?;
    let meta = std::fs::metadata(dest_path).map_err(|e| e.to_string())?;
    let size = meta.len() as i64;
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let rel = dest_path
        .strip_prefix(&download_dir)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| {
            dest_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download.bin")
                .to_string()
        });
    let fast_hash = compute_fast_hash(dest_path, meta.len()).map_err(|e| e.to_string())?;
    let container = dest_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());
    let item = MediaItem {
        id: stable_item_id(&folder.id, &rel),
        canonical_key: canonical_key.to_string(),
        folder_id: folder.id,
        relative_path: rel,
        title: title.to_string(),
        category,
        size_bytes: size,
        mtime_ms,
        fast_hash,
        container,
        updated_at_ms: now_ms(),
        year: None,
        season: None,
        episode: None,
        tmdb_id: None,
        anilist_id: None,
        rating: None,
        overview: None,
        genres: Vec::new(),
        poster_url: None,
        backdrop_url: None,
        thumbnail_url: None,
        match_source: None,
        metadata_locked: false,
    };
    db.apply_scan_changes(&identity.device_id, &[item], &[])
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_concurrency_distinguishes_lan_and_tailscale() {
        assert_eq!(adaptive_concurrency("192.168.1.44:47820"), 2);
        assert_eq!(adaptive_concurrency("10.0.0.5:47820"), 2);
        assert_eq!(adaptive_concurrency("172.16.4.2:47820"), 2);
        assert_eq!(adaptive_concurrency("100.64.0.2:47820"), 4);
        assert_eq!(adaptive_concurrency("172.32.0.1:47820"), 4);
    }

    #[test]
    fn sanitizes_traversal_and_reserved_chars() {
        assert_eq!(sanitize_file_name("../../evil:movie?.mkv"), "evil_movie_.mkv");
        assert_eq!(sanitize_file_name("folder\\clip.mp4"), "clip.mp4");
        assert_eq!(sanitize_file_name("..."), "download.bin");
    }

    #[test]
    fn plans_exact_chunks_covering_every_byte() {
        let chunks = plan_chunks(10_000, 3_000);
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].offset, 0);
        assert_eq!(chunks[0].length, 3_000);
        assert_eq!(chunks[3].offset, 9_000);
        assert_eq!(chunks[3].length, 1_000);
    }

    #[test]
    fn upload_jobs_persist_in_sqlite_across_pause_and_fail() {
        let db = Database::open_in_memory().unwrap();
        let rep = TransferProgressReport {
            transfer_id: "tx-abc".into(),
            item_id: "it-1".into(),
            title: "Sample".into(),
            file_name: "sample.mkv".into(),
            total_bytes: 1_000,
            transferred_bytes: 400,
            speed_bps: 0,
            eta_seconds: None,
            status: TransferStatus::Paused,
            concurrency: 4,
        };
        db.upsert_upload_job("peer-a", "Phone A", &rep).unwrap();
        let jobs = db.list_transfer_jobs().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].direction, "upload");
        assert_eq!(jobs[0].status, TransferStatus::Paused);
        assert_eq!(jobs[0].downloaded_bytes, 400);
    }
}
