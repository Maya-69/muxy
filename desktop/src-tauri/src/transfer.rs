use crate::db::Database;
use crate::models::{
    now_ms, FolderCategory, MediaItem, TransferChunk, TransferJob, TransferManifest,
    TransferStatus,
};
use crate::net::normalize_base_url;
use crate::scanner::{compute_fast_hash, stable_item_id};
use reqwest::header::RANGE;
use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const DEFAULT_CHUNK_SIZE: usize = 4 * 1024 * 1024; // 4 MiB
pub const MIN_CHUNK_SIZE: usize = 64 * 1024; // 64 KiB
pub const MAX_CHUNK_SIZE: usize = 16 * 1024 * 1024; // 16 MiB
/// Compute per-chunk BLAKE3 hashes upfront in the manifest for files up to 512 MiB
/// so downloads of massive multi-GB remuxes start instantly without blocking.
pub const MANIFEST_HASH_MAX_BYTES: u64 = 512 * 1024 * 1024;
const MAX_CHUNK_RETRIES: u32 = 4;

pub fn clamp_chunk_size(requested: Option<usize>) -> usize {
    requested
        .unwrap_or(DEFAULT_CHUNK_SIZE)
        .clamp(MIN_CHUNK_SIZE, MAX_CHUNK_SIZE)
}

/// Adaptive stream concurrency: fewer streams on local LAN to avoid disk thrashing,
/// more parallel Range streams over Tailscale/WAN to hide RTT latency.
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
        6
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

/// Strips directory segments and characters disallowed on Windows/Linux filesystems.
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

/// Generates a non-colliding destination path inside `download_dir`.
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

#[derive(Default)]
pub struct TransferManager {
    controls: Mutex<HashMap<String, Arc<JobControl>>>,
}

pub struct JobControl {
    pause: AtomicBool,
    cancel: AtomicBool,
}

impl JobControl {
    fn new() -> Self {
        Self {
            pause: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }

    fn is_stopped(&self) -> bool {
        self.pause.load(Ordering::Relaxed) || self.cancel.load(Ordering::Relaxed)
    }
}

impl TransferManager {
    pub fn new() -> Self {
        Self {
            controls: Mutex::new(HashMap::new()),
        }
    }

    fn register(&self, job_id: &str) -> Arc<JobControl> {
        let ctrl = Arc::new(JobControl::new());
        if let Ok(mut map) = self.controls.lock() {
            map.insert(job_id.to_string(), ctrl.clone());
        }
        ctrl
    }

    fn unregister(&self, job_id: &str) {
        if let Ok(mut map) = self.controls.lock() {
            map.remove(job_id);
        }
    }

    pub fn request_pause(&self, job_id: &str) {
        if let Ok(map) = self.controls.lock() {
            if let Some(ctrl) = map.get(job_id) {
                ctrl.pause.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn request_cancel(&self, job_id: &str) {
        if let Ok(map) = self.controls.lock() {
            if let Some(ctrl) = map.get(job_id) {
                ctrl.cancel.store(true, Ordering::Relaxed);
            }
        }
    }
}

pub fn transfer_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn enqueue_and_spawn(
    db: Arc<Database>,
    mgr: Arc<TransferManager>,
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
        return Err(format!(
            "DEVICE_OFFLINE: {} is currently offline.",
            peer.info.name
        ));
    }

    let entry = db
        .merged_catalog(&identity)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|e| e.item.id == item_id && e.device_id == peer_id)
        .ok_or_else(|| "ITEM_NOT_FOUND: Item not found in peer catalog.".to_string())?;

    let addr = peer
        .info
        .addresses
        .first()
        .ok_or_else(|| "DEVICE_OFFLINE: No reachable address for peer.".to_string())?;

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
    let job_id = format!("tx-{}", &Uuid::new_v4().simple().to_string()[..12]);
    let part_path = download_dir.join(format!(".{job_id}.{file_name}.muxy-part"));
    let concurrency = adaptive_concurrency(addr);
    let now = now_ms();

    let job = TransferJob {
        id: job_id.clone(),
        item_id: entry.item.id,
        canonical_key: entry.item.canonical_key,
        peer_id: peer.info.id,
        peer_name: peer.info.name,
        file_name,
        title: entry.item.title,
        category: entry.item.category,
        dest_path: dest_path.to_string_lossy().to_string(),
        part_path: part_path.to_string_lossy().to_string(),
        total_bytes: entry.item.size_bytes.max(0) as u64,
        chunk_size: DEFAULT_CHUNK_SIZE,
        total_chunks: 0,
        completed_chunks: 0,
        downloaded_bytes: 0,
        speed_bps: 0,
        eta_seconds: None,
        status: TransferStatus::Queued,
        error: None,
        created_at_ms: now,
        updated_at_ms: now,
        concurrency,
        expected_fast_hash: entry.item.fast_hash,
    };

    db.insert_transfer_job(&job).map_err(|e| e.to_string())?;
    spawn_transfer_worker(db, mgr, port, job_id);
    Ok(job)
}

pub fn spawn_transfer_worker(
    db: Arc<Database>,
    mgr: Arc<TransferManager>,
    port: u16,
    job_id: String,
) {
    let ctrl = mgr.register(&job_id);
    tauri::async_runtime::spawn(async move {
        let client = transfer_http_client();
        let res = run_transfer_job(&db, &client, port, &job_id, &ctrl).await;
        if let Err(err) = res {
            if ctrl.cancel.load(Ordering::Relaxed) {
                if let Ok(Some(j)) = db.get_transfer_job(&job_id) {
                    let _ = std::fs::remove_file(&j.part_path);
                }
                let _ = db.update_transfer_status(&job_id, TransferStatus::Cancelled, None);
            } else if ctrl.pause.load(Ordering::Relaxed) {
                let _ = db.update_transfer_status(&job_id, TransferStatus::Paused, None);
            } else {
                let _ = db.update_transfer_status(&job_id, TransferStatus::Failed, Some(&err));
            }
        }
        mgr.unregister(&job_id);
    });
}

/// Core resumable transfer loop — decoupled from Tauri runtime for direct unit/fault testing.
pub async fn run_transfer_job(
    db: &Arc<Database>,
    client: &reqwest::Client,
    port: u16,
    job_id: &str,
    ctrl: &Arc<JobControl>,
) -> Result<(), String> {
    let mut job = db
        .get_transfer_job(job_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Transfer job not found.".to_string())?;

    if ctrl.cancel.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    if ctrl.pause.load(Ordering::Relaxed) {
        return Err("Paused".into());
    }

    let peer = db
        .find_peer_by_id(&job.peer_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "DEVICE_OFFLINE: Peer is no longer paired.".to_string())?;

    if peer.info.addresses.is_empty() {
        return Err("DEVICE_OFFLINE: No reachable address for peer.".to_string());
    }

    // Try every known peer address (Tailscale & LAN) so the transfer uses whichever is reachable.
    let mut reachable_base: Option<String> = None;
    let mut last_connect_err = String::new();
    for addr in &peer.info.addresses {
        let candidate = normalize_base_url(addr);
        match client
            .get(format!("{candidate}/api/v1/health"))
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                reachable_base = Some(candidate);
                break;
            }
            Ok(resp) => {
                last_connect_err = format!("{candidate} returned HTTP {}", resp.status());
            }
            Err(e) => {
                let reason = if e.is_timeout() {
                    "timed out"
                } else if e.is_connect() {
                    "connection refused"
                } else {
                    "network error"
                };
                last_connect_err = format!("{candidate} ({reason})");
            }
        }
    }
    let Some(base) = reachable_base else {
        return Err(format!(
            "DEVICE_OFFLINE: Could not reach {} at {}. Open Muxy on {} and tap Devices -> Start Host.",
            peer.info.name, last_connect_err, peer.info.name
        ));
    };

    db.update_transfer_status(job_id, TransferStatus::Running, None)
        .map_err(|e| e.to_string())?;

    // 1. Fetch manifest and persist chunk plan only if not already stored (preserves resume state)
    let mut chunks = db
        .list_transfer_chunks(job_id)
        .map_err(|e| e.to_string())?;

    if chunks.is_empty() {
        let manifest_url = format!(
            "{base}/api/v1/transfer/manifest/{}?chunkSize={DEFAULT_CHUNK_SIZE}",
            job.item_id
        );
        let resp = client
            .get(&manifest_url)
            .bearer_auth(&peer.auth_token)
            .send()
            .await
            .map_err(|e| {
                let reason = if e.is_timeout() {
                    "timed out"
                } else if e.is_connect() {
                    "connection refused"
                } else {
                    "request failed"
                };
                format!(
                    "DEVICE_OFFLINE: Could not fetch transfer manifest from {base} ({reason}). Make sure Host Service is running on {}.",
                    peer.info.name
                )
            })?;

        let manifest: TransferManifest = if resp.status().is_success() {
            resp.json()
                .await
                .map_err(|e| format!("Invalid transfer manifest: {e}"))?
        } else if resp.status() == reqwest::StatusCode::NOT_FOUND && job.total_bytes > 0 {
            // Backward-compatible fallback for older peer builds without /transfer/manifest
            TransferManifest {
                item_id: job.item_id.clone(),
                file_name: job.file_name.clone(),
                total_bytes: job.total_bytes,
                chunk_size: DEFAULT_CHUNK_SIZE,
                fast_hash: job.expected_fast_hash.clone(),
                full_blake3: None,
                chunks: plan_chunks(job.total_bytes, DEFAULT_CHUNK_SIZE),
            }
        } else {
            return Err(format!(
                "TRANSFER_FAILED: Peer returned HTTP {} for manifest.",
                resp.status()
            ));
        };

        job.total_bytes = manifest.total_bytes;
        job.chunk_size = manifest.chunk_size;
        job.total_chunks = manifest.chunks.len();
        if !manifest.fast_hash.is_empty() {
            job.expected_fast_hash = manifest.fast_hash;
        }
        db.save_transfer_manifest(job_id, &job, &manifest.chunks)
            .map_err(|e| e.to_string())?;
        chunks = db
            .list_transfer_chunks(job_id)
            .map_err(|e| e.to_string())?;
    }

    // 2. Ensure .muxy-part exists and is pre-allocated to exact final size
    let part_path = PathBuf::from(&job.part_path);
    if let Some(parent) = part_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .read(true)
        .truncate(false)
        .open(&part_path)
        .map_err(|e| format!("STORAGE_ERROR: Cannot open partial file: {e}"))?;
    file.set_len(job.total_bytes)
        .map_err(|e| format!("STORAGE_FULL: Cannot pre-allocate {} bytes ({e})", job.total_bytes))?;
    let shared_file = Arc::new(Mutex::new(file));

    let pending: Arc<Mutex<VecDeque<(TransferChunk, bool)>>> = Arc::new(Mutex::new(
        chunks
            .iter()
            .filter(|(_, done)| !*done)
            .cloned()
            .collect(),
    ));

    let already_done_bytes: u64 = chunks
        .iter()
        .filter(|(_, done)| *done)
        .map(|(c, _)| c.length)
        .sum();
    let already_done_count: usize = chunks.iter().filter(|(_, done)| *done).count();

    let session_bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let total_done_bytes = Arc::new(std::sync::atomic::AtomicU64::new(already_done_bytes));
    let total_done_count = Arc::new(std::sync::atomic::AtomicUsize::new(already_done_count));
    let started_at = Instant::now();
    let first_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    let worker_count = job.concurrency.clamp(1, 8).min(pending.lock().unwrap().len().max(1));
    let stream_url = format!("{base}/api/v1/stream/{}", job.item_id);
    let total_bytes = job.total_bytes;
    let total_chunks = chunks.len();

    let mut handles = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let pending = pending.clone();
        let client = client.clone();
        let stream_url = stream_url.clone();
        let token = peer.auth_token.clone();
        let shared_file = shared_file.clone();
        let db = db.clone();
        let job_id = job_id.to_string();
        let ctrl = ctrl.clone();
        let session_bytes = session_bytes.clone();
        let total_done_bytes = total_done_bytes.clone();
        let total_done_count = total_done_count.clone();
        let first_err = first_err.clone();

        handles.push(tokio::spawn(async move {
            loop {
                if ctrl.is_stopped() || first_err.lock().unwrap().is_some() {
                    break;
                }
                let next = { pending.lock().unwrap().pop_front() };
                let Some((chunk, _)) = next else { break };

                match download_and_verify_chunk(&client, &stream_url, &token, &chunk, total_bytes, &ctrl).await {
                    Ok(bytes) => {
                        let file_clone = shared_file.clone();
                        let offset = chunk.offset;
                        let write_res = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
                            let mut f = file_clone.lock().unwrap();
                            f.seek(SeekFrom::Start(offset))?;
                            f.write_all(&bytes)?;
                            Ok(())
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| e.to_string()));

                        if let Err(err) = write_res {
                            let mut guard = first_err.lock().unwrap();
                            if guard.is_none() {
                                *guard = Some(format!("STORAGE_ERROR: {err}"));
                            }
                            break;
                        }

                        let done_b = total_done_bytes.fetch_add(chunk.length, Ordering::Relaxed) + chunk.length;
                        let done_c = total_done_count.fetch_add(1, Ordering::Relaxed) + 1;
                        let sess_b = session_bytes.fetch_add(chunk.length, Ordering::Relaxed) + chunk.length;
                        let elapsed = started_at.elapsed().as_secs_f64().max(0.05);
                        let speed = (sess_b as f64 / elapsed) as u64;
                        let eta = if speed > 0 && total_bytes > done_b {
                            Some(((total_bytes - done_b) as f64 / speed as f64).ceil() as u64)
                        } else {
                            Some(0)
                        };

                        let _ = db.mark_transfer_chunk_done(
                            &job_id,
                            chunk.index,
                            done_c,
                            done_b,
                            speed,
                            eta,
                        );
                        let _ = total_chunks;
                    }
                    Err(err) => {
                        if !ctrl.is_stopped() {
                            let mut guard = first_err.lock().unwrap();
                            if guard.is_none() {
                                *guard = Some(err);
                            }
                        }
                        break;
                    }
                }
            }
        }));
    }

    for h in handles {
        let _ = h.await;
    }

    if ctrl.cancel.load(Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    if ctrl.pause.load(Ordering::Relaxed) {
        return Err("Paused".into());
    }
    if let Some(err) = first_err.lock().unwrap().take() {
        return Err(err);
    }

    // 3. Flush file handle and verify assembled file before atomic rename
    {
        let f = shared_file.lock().unwrap();
        f.sync_all()
            .map_err(|e| format!("STORAGE_ERROR: Flush failed ({e})"))?;
    }
    drop(shared_file);

    db.update_transfer_status(job_id, TransferStatus::Verifying, None)
        .map_err(|e| e.to_string())?;

    let actual_len = std::fs::metadata(&part_path)
        .map_err(|e| format!("STORAGE_ERROR: {e}"))?
        .len();
    if actual_len != job.total_bytes {
        return Err(format!(
            "CHECKSUM_MISMATCH: Expected {} bytes, got {actual_len} bytes.",
            job.total_bytes
        ));
    }

    // Enforce BLAKE3 fast_hash match when the source uses full 64-hex BLAKE3 (Desktop peers)
    if job.expected_fast_hash.len() == 64 {
        let pp = part_path.clone();
        let expected = job.expected_fast_hash.clone();
        let size = job.total_bytes;
        let actual_hash = tokio::task::spawn_blocking(move || compute_fast_hash(&pp, size))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("STORAGE_ERROR: {e}"))?;
        if actual_hash != expected {
            return Err("CHECKSUM_MISMATCH: Final file fingerprint did not match source.".into());
        }
    }

    // 4. Atomic rename into Downloads/muxy
    let dest_path = PathBuf::from(&job.dest_path);
    if let Some(parent) = dest_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::rename(&part_path, &dest_path)
        .map_err(|e| format!("STORAGE_ERROR: Could not finalize downloaded file ({e})"))?;

    // 5. Auto-index the downloaded file into local library
    let _ = index_downloaded_file(db, port, &dest_path, job.category, &job.title, &job.canonical_key);
    let _ = db.mark_transfer_completed(job_id);
    Ok(())
}

async fn download_and_verify_chunk(
    client: &reqwest::Client,
    stream_url: &str,
    token: &str,
    chunk: &TransferChunk,
    total_bytes: u64,
    ctrl: &Arc<JobControl>,
) -> Result<Vec<u8>, String> {
    let end = chunk.offset + chunk.length - 1;
    let range_val = format!("bytes={}-{}", chunk.offset, end);
    let mut last_err = String::new();

    for attempt in 0..MAX_CHUNK_RETRIES {
        if ctrl.is_stopped() {
            return Err("Stopped".into());
        }
        let resp = client
            .get(stream_url)
            .bearer_auth(token)
            .header(RANGE, &range_val)
            .send()
            .await;

        match resp {
            Ok(r) if r.status() == reqwest::StatusCode::PARTIAL_CONTENT
                || (r.status() == reqwest::StatusCode::OK && chunk.offset == 0 && chunk.length == total_bytes) =>
            {
                match r.bytes().await {
                    Ok(buf) => {
                        if buf.len() as u64 != chunk.length {
                            last_err = format!(
                                "Incomplete chunk {}: expected {} bytes, got {}.",
                                chunk.index,
                                chunk.length,
                                buf.len()
                            );
                        } else if let Some(ref expected) = chunk.blake3 {
                            let actual = blake3::hash(&buf).to_hex().to_string();
                            if &actual == expected {
                                return Ok(buf.to_vec());
                            }
                            last_err = format!(
                                "CHECKSUM_MISMATCH: Chunk {} failed BLAKE3 verification.",
                                chunk.index
                            );
                        } else {
                            return Ok(buf.to_vec());
                        }
                    }
                    Err(e) => {
                        last_err = format!("Network read error on chunk {}: {e}", chunk.index);
                    }
                }
            }
            Ok(r) => {
                last_err = format!(
                    "Peer returned HTTP {} for chunk {}.",
                    r.status(),
                    chunk.index
                );
            }
            Err(e) => {
                last_err = format!("Network error on chunk {}: {e}", chunk.index);
            }
        }

        if attempt + 1 < MAX_CHUNK_RETRIES && !ctrl.is_stopped() {
            let backoff_ms = 250u64 * (1u64 << attempt);
            tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
        }
    }

    Err(last_err)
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
    };
    db.apply_scan_changes(&identity.device_id, &[item], &[])
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{DeviceInfo, Platform};
    use crate::server::{build_router, AppState};

    #[test]
    fn adaptive_concurrency_distinguishes_lan_and_tailscale() {
        assert_eq!(adaptive_concurrency("192.168.1.44:47820"), 2);
        assert_eq!(adaptive_concurrency("10.0.0.5:47820"), 2);
        assert_eq!(adaptive_concurrency("172.16.4.2:47820"), 2);
        assert_eq!(adaptive_concurrency("100.88.208.60:47820"), 6);
        assert_eq!(adaptive_concurrency("172.32.0.1:47820"), 6);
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

    #[tokio::test]
    async fn downloads_resumes_after_partial_drop_and_matches_blake3() {
        // Set up source peer with ~300 KiB payload across 5 chunks (64 KiB each)
        let tmp = std::env::temp_dir().join(format!("muxy_tx_test_{}", Uuid::new_v4()));
        let src_dir = tmp.join("src");
        let dst_dir = tmp.join("dst");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();

        let src_file = src_dir.join("episode01.mkv");
        let payload: Vec<u8> = (0u8..=251).cycle().take(300 * 1024).collect();
        std::fs::write(&src_file, &payload).unwrap();
        let src_fast_hash = compute_fast_hash(&src_file, payload.len() as u64).unwrap();
        let expected_full = blake3::hash(&payload).to_hex().to_string();

        let src_db = Arc::new(Database::open_in_memory().unwrap());
        let src_id = src_db.get_identity(0);
        let src_folder = src_db
            .add_folder("Anime", &src_dir.to_string_lossy(), FolderCategory::Anime)
            .unwrap();
        let item = MediaItem {
            id: "ep-1".into(),
            canonical_key: format!("hash:{}", &src_fast_hash[..24]),
            folder_id: src_folder.id,
            relative_path: "episode01.mkv".into(),
            title: "Episode 01".into(),
            category: FolderCategory::Anime,
            size_bytes: payload.len() as i64,
            mtime_ms: 1,
            fast_hash: src_fast_hash.clone(),
            container: Some("mkv".into()),
            updated_at_ms: now_ms(),
        };
        src_db
            .apply_scan_changes(&src_id.device_id, &[item.clone()], &[])
            .unwrap();

        let token = src_db.local_stream_token();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(AppState { db: src_db, port })).await;
        });

        // Destination client DB with paired source peer
        let dst_db = Arc::new(Database::open_in_memory().unwrap());
        dst_db
            .set_meta("download_dir", &dst_dir.to_string_lossy())
            .unwrap();
        let peer = DeviceInfo {
            id: src_id.device_id.clone(),
            name: "Source PC".into(),
            platform: Platform::Linux,
            online: true,
            last_seen_ms: now_ms(),
            addresses: vec![format!("127.0.0.1:{port}")],
            can_host: true,
            version: "0.1.0-alpha.1".into(),
        };
        dst_db.upsert_peer(&peer, &token).unwrap();

        // Simulate a mid-transfer crash: build manifest, pre-write chunks 0..2, mark only chunks 0..2 done
        let manifest =
            build_manifest("ep-1", "episode01.mkv", &src_file, &src_fast_hash, Some(MIN_CHUNK_SIZE), Some(true)).unwrap();
        assert_eq!(manifest.chunks.len(), 5);
        assert!(manifest.full_blake3.as_deref() == Some(expected_full.as_str()));

        let dest_path = dst_dir.join("episode01.mkv");
        let part_path = dst_dir.join(".tx-resume.episode01.mkv.muxy-part");
        let mut pf = File::create(&part_path).unwrap();
        pf.set_len(payload.len() as u64).unwrap();
        pf.write_all(&payload[..(2 * MIN_CHUNK_SIZE)]).unwrap();
        pf.sync_all().unwrap();
        drop(pf);

        let now = now_ms();
        let job = TransferJob {
            id: "tx-resume".into(),
            item_id: "ep-1".into(),
            canonical_key: item.canonical_key.clone(),
            peer_id: peer.id.clone(),
            peer_name: peer.name.clone(),
            file_name: "episode01.mkv".into(),
            title: "Episode 01".into(),
            category: FolderCategory::Anime,
            dest_path: dest_path.to_string_lossy().to_string(),
            part_path: part_path.to_string_lossy().to_string(),
            total_bytes: payload.len() as u64,
            chunk_size: MIN_CHUNK_SIZE,
            total_chunks: manifest.chunks.len(),
            completed_chunks: 0,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            status: TransferStatus::Paused,
            error: None,
            created_at_ms: now,
            updated_at_ms: now,
            concurrency: 2,
            expected_fast_hash: src_fast_hash.clone(),
        };
        dst_db.insert_transfer_job(&job).unwrap();
        dst_db
            .save_transfer_manifest("tx-resume", &job, &manifest.chunks)
            .unwrap();
        dst_db
            .mark_transfer_chunk_done("tx-resume", 0, 1, MIN_CHUNK_SIZE as u64, 1000, Some(1))
            .unwrap();
        dst_db
            .mark_transfer_chunk_done("tx-resume", 1, 2, (2 * MIN_CHUNK_SIZE) as u64, 1000, Some(1))
            .unwrap();

        // Resume remaining chunks (2, 3, 4) -> verify final BLAKE3 & local auto-index
        let ctrl = Arc::new(JobControl::new());
        let client = transfer_http_client();
        run_transfer_job(&dst_db, &client, 0, "tx-resume", &ctrl)
            .await
            .expect("resume transfer should succeed");

        let finished = dst_db.get_transfer_job("tx-resume").unwrap().unwrap();
        assert_eq!(finished.status, TransferStatus::Completed);
        assert_eq!(finished.completed_chunks, 5);
        assert!(!part_path.exists());
        let downloaded = std::fs::read(&dest_path).unwrap();
        assert_eq!(blake3::hash(&downloaded).to_hex().to_string(), expected_full);
        assert_eq!(dst_db.local_item_count(&dst_db.get_identity(0).device_id), 1);

        server_task.abort();
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
