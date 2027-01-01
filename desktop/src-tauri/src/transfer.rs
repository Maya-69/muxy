use crate::db::Database;
use crate::models::{
    now_ms, FolderCategory, MediaItem, TransferChunk, TransferJob, TransferManifest,
    TransferProgressReport, TransferStatus,
};
use crate::net::normalize_base_url;
use crate::scanner::{compute_fast_hash, stable_item_id};
use reqwest::header::RANGE;
use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Notify;
use uuid::Uuid;

pub const DEFAULT_CHUNK_SIZE: usize = 4 * 1024 * 1024; // 4 MiB
pub const MIN_CHUNK_SIZE: usize = 64 * 1024; // 64 KiB
pub const MAX_CHUNK_SIZE: usize = 16 * 1024 * 1024; // 16 MiB
pub const MANIFEST_HASH_MAX_BYTES: u64 = 512 * 1024 * 1024;
const MAX_CHUNK_RETRIES: u32 = 4;
const UPLOAD_TTL_MS: i64 = 15_000;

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

#[derive(Clone)]
pub struct LiveStats {
    pub downloaded_bytes: u64,
    pub completed_chunks: usize,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub status: TransferStatus,
}

#[derive(Default)]
pub struct TransferManager {
    controls: Mutex<HashMap<String, Arc<JobControl>>>,
    live: Mutex<HashMap<String, LiveStats>>,
    uploads: Mutex<HashMap<String, TransferJob>>,
}

pub struct JobControl {
    pause: AtomicBool,
    cancel: AtomicBool,
    notify: Notify,
}

impl JobControl {
    pub fn new() -> Self {
        Self {
            pause: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            notify: Notify::new(),
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.pause.load(Ordering::Relaxed) || self.cancel.load(Ordering::Relaxed)
    }

    pub fn trigger_pause(&self) {
        self.pause.store(true, Ordering::Relaxed);
        self.notify.notify_waiters();
    }

    pub fn trigger_cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.notify.notify_waiters();
    }

    pub async fn stopped(&self) {
        loop {
            if self.is_stopped() {
                return;
            }
            self.notify.notified().await;
        }
    }
}

impl TransferManager {
    pub fn new() -> Self {
        Self {
            controls: Mutex::new(HashMap::new()),
            live: Mutex::new(HashMap::new()),
            uploads: Mutex::new(HashMap::new()),
        }
    }

    /// Atomically registers a worker for `job_id`, preventing duplicate concurrent workers.
    pub fn try_register(&self, job_id: &str) -> Option<Arc<JobControl>> {
        let mut map = self.controls.lock().ok()?;
        if map.contains_key(job_id) {
            return None;
        }
        let ctrl = Arc::new(JobControl::new());
        map.insert(job_id.to_string(), ctrl.clone());
        Some(ctrl)
    }

    fn unregister(&self, job_id: &str) {
        if let Ok(mut map) = self.controls.lock() {
            map.remove(job_id);
        }
        if let Ok(mut live) = self.live.lock() {
            live.remove(job_id);
        }
    }

    pub fn is_active(&self, job_id: &str) -> bool {
        self.controls
            .lock()
            .map(|m| m.contains_key(job_id))
            .unwrap_or(false)
    }

    pub fn update_live(&self, job_id: &str, stats: LiveStats) {
        if let Ok(mut map) = self.live.lock() {
            map.insert(job_id.to_string(), stats);
        }
    }

    pub fn get_live(&self, job_id: &str) -> Option<LiveStats> {
        self.live.lock().ok()?.get(job_id).cloned()
    }

    pub fn request_pause(&self, job_id: &str) {
        if let Ok(map) = self.controls.lock() {
            if let Some(ctrl) = map.get(job_id) {
                ctrl.trigger_pause();
            }
        }
        if let Ok(mut live) = self.live.lock() {
            if let Some(s) = live.get_mut(job_id) {
                s.status = TransferStatus::Paused;
                s.speed_bps = 0;
                s.eta_seconds = None;
            }
        }
    }

    pub fn request_cancel(&self, job_id: &str) {
        if let Ok(map) = self.controls.lock() {
            if let Some(ctrl) = map.get(job_id) {
                ctrl.trigger_cancel();
            }
        }
    }

    /// Records a peer-reported upload so the sending device displays live upload progress.
    pub fn record_upload_report(&self, peer_id: &str, peer_name: &str, report: TransferProgressReport) {
        let key = format!("{peer_id}::{}", report.transfer_id);
        let now = now_ms();
        let Ok(mut map) = self.uploads.lock() else { return };
        if matches!(report.status, TransferStatus::Cancelled) {
            map.remove(&key);
            return;
        }
        let job = TransferJob {
            id: format!("up-{}", report.transfer_id),
            item_id: report.item_id,
            canonical_key: String::new(),
            peer_id: peer_id.to_string(),
            peer_name: peer_name.to_string(),
            file_name: report.file_name,
            title: report.title,
            category: FolderCategory::Personal,
            dest_path: String::new(),
            part_path: String::new(),
            total_bytes: report.total_bytes,
            chunk_size: DEFAULT_CHUNK_SIZE,
            total_chunks: 0,
            completed_chunks: 0,
            downloaded_bytes: report.transferred_bytes.min(report.total_bytes),
            speed_bps: report.speed_bps,
            eta_seconds: report.eta_seconds,
            status: report.status,
            error: None,
            created_at_ms: now,
            updated_at_ms: now,
            concurrency: report.concurrency.max(1),
            expected_fast_hash: String::new(),
            direction: "upload".into(),
        };
        map.insert(key, job);
    }

    pub fn list_uploads(&self) -> Vec<TransferJob> {
        let now = now_ms();
        let Ok(mut map) = self.uploads.lock() else { return Vec::new() };
        map.retain(|_, job| {
            let age = now.saturating_sub(job.updated_at_ms);
            match job.status {
                TransferStatus::Completed => age <= 30_000,
                TransferStatus::Paused | TransferStatus::Failed => age <= 120_000,
                _ => age <= UPLOAD_TTL_MS,
            }
        });
        let mut out: Vec<TransferJob> = map.values().cloned().collect();
        out.sort_by(|a, b| b.updated_at_ms.cmp(&a.updated_at_ms));
        out
    }

    /// Merges DB download jobs with real-time in-memory byte counters and active incoming uploads.
    pub fn list_all_transfers(&self, db: &Database) -> Result<Vec<TransferJob>, String> {
        let mut jobs = db.list_transfer_jobs().map_err(|e| e.to_string())?;
        for job in &mut jobs {
            if let Some(live) = self.get_live(&job.id) {
                job.downloaded_bytes = live.downloaded_bytes.min(job.total_bytes.max(live.downloaded_bytes));
                job.completed_chunks = live.completed_chunks;
                job.speed_bps = live.speed_bps;
                job.eta_seconds = live.eta_seconds;
                if self.is_active(&job.id) && live.status == TransferStatus::Running {
                    job.status = TransferStatus::Running;
                }
            }
        }
        let mut uploads = self.list_uploads();
        uploads.append(&mut jobs);
        uploads.sort_by(|a, b| b.updated_at_ms.cmp(&a.updated_at_ms));
        Ok(uploads)
    }
}

pub fn transfer_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

async fn send_progress_report(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    job: &TransferJob,
    transferred_bytes: u64,
    speed_bps: u64,
    eta_seconds: Option<u64>,
    status: TransferStatus,
) {
    let payload = TransferProgressReport {
        transfer_id: job.id.clone(),
        item_id: job.item_id.clone(),
        title: job.title.clone(),
        file_name: job.file_name.clone(),
        total_bytes: job.total_bytes,
        transferred_bytes,
        speed_bps,
        eta_seconds,
        status,
        concurrency: job.concurrency,
    };
    let _ = client
        .post(format!("{base}/api/v1/transfers/report"))
        .bearer_auth(token)
        .timeout(Duration::from_secs(2))
        .json(&payload)
        .send()
        .await;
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
        direction: "download".into(),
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
    // Prevent duplicate concurrent workers for the same job during rapid pause/resume clicks.
    let Some(ctrl) = mgr.try_register(&job_id) else {
        return;
    };
    let mgr_clone = mgr.clone();
    tauri::async_runtime::spawn(async move {
        let client = transfer_http_client();
        let res = run_transfer_job(&db, &client, port, &job_id, &ctrl, Some(mgr_clone.clone())).await;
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
        mgr_clone.unregister(&job_id);
    });
}

/// Core resumable transfer loop with live byte-level progress & instant pause abort.
pub async fn run_transfer_job(
    db: &Arc<Database>,
    client: &reqwest::Client,
    port: u16,
    job_id: &str,
    ctrl: &Arc<JobControl>,
    mgr: Option<Arc<TransferManager>>,
) -> Result<(), String> {
    let mut job = db
        .get_transfer_job(job_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Transfer job not found.".to_string())?;

    if ctrl.is_stopped() {
        return Err("Stopped".into());
    }

    let peer = db
        .find_peer_by_id(&job.peer_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "DEVICE_OFFLINE: Peer is no longer paired.".to_string())?;

    if peer.info.addresses.is_empty() {
        return Err("DEVICE_OFFLINE: No reachable address for peer.".to_string());
    }

    // Probe every known peer address (Tailscale & LAN) to pick whichever is reachable.
    let mut reachable_base: Option<String> = None;
    let mut last_connect_err = String::new();
    for addr in &peer.info.addresses {
        let candidate = normalize_base_url(addr);
        let probe = tokio::select! {
            _ = ctrl.stopped() => return Err("Stopped".into()),
            r = client.get(format!("{candidate}/api/v1/health")).timeout(Duration::from_secs(4)).send() => r,
        };
        match probe {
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
        let resp = tokio::select! {
            _ = ctrl.stopped() => return Err("Stopped".into()),
            r = client.get(&manifest_url).bearer_auth(&peer.auth_token).timeout(Duration::from_secs(20)).send() => r,
        }
        .map_err(|e| {
            let reason = if e.is_timeout() {
                "timed out"
            } else if e.is_connect() {
                "connection refused"
            } else {
                "request failed"
            };
            format!("DEVICE_OFFLINE: Could not fetch manifest from {base} ({reason}).")
        })?;

        let manifest: TransferManifest = if resp.status().is_success() {
            resp.json()
                .await
                .map_err(|e| format!("Invalid transfer manifest: {e}"))?
        } else if resp.status() == reqwest::StatusCode::NOT_FOUND && job.total_bytes > 0 {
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

    // 2. Open .muxy-part without truncating completed chunks on resume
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
    let current_len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if current_len != job.total_bytes {
        file.set_len(job.total_bytes)
            .map_err(|e| format!("STORAGE_FULL: Cannot pre-allocate {} bytes ({e})", job.total_bytes))?;
    }
    let shared_file = Arc::new(Mutex::new(file));

    let pending: Arc<Mutex<VecDeque<(TransferChunk, bool)>>> = Arc::new(Mutex::new(
        chunks.iter().filter(|(_, done)| !*done).cloned().collect(),
    ));

    let already_done_bytes: u64 = chunks
        .iter()
        .filter(|(_, done)| *done)
        .map(|(c, _)| c.length)
        .sum();
    let already_done_count: usize = chunks.iter().filter(|(_, done)| *done).count();

    let session_bytes = Arc::new(AtomicU64::new(0));
    let completed_bytes = Arc::new(AtomicU64::new(already_done_bytes));
    let live_bytes = Arc::new(AtomicU64::new(already_done_bytes));
    let done_count = Arc::new(AtomicUsize::new(already_done_count));
    let started_at = Instant::now();
    let first_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let total_bytes = job.total_bytes;

    // Seed live stats immediately so UI shows exact resumed progress at t=0
    if let Some(ref m) = mgr {
        m.update_live(
            job_id,
            LiveStats {
                downloaded_bytes: already_done_bytes,
                completed_chunks: already_done_count,
                speed_bps: 0,
                eta_seconds: None,
                status: TransferStatus::Running,
            },
        );
    }

    // Background reporter pushes live upload status to sender peer every 1s
    let report_stop = Arc::new(AtomicBool::new(false));
    let report_handle = {
        let report_stop = report_stop.clone();
        let client = client.clone();
        let base = base.clone();
        let token = peer.auth_token.clone();
        let job_snap = job.clone();
        let live_bytes = live_bytes.clone();
        let session_bytes = session_bytes.clone();
        let ctrl = ctrl.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(900));
            while !report_stop.load(Ordering::Relaxed) && !ctrl.is_stopped() {
                ticker.tick().await;
                if report_stop.load(Ordering::Relaxed) || ctrl.is_stopped() {
                    break;
                }
                let lb = live_bytes.load(Ordering::Relaxed);
                let sb = session_bytes.load(Ordering::Relaxed);
                let elapsed = started_at.elapsed().as_secs_f64().max(0.1);
                let speed = (sb as f64 / elapsed) as u64;
                let eta = if speed > 0 && total_bytes > lb {
                    Some(((total_bytes - lb) as f64 / speed as f64).ceil() as u64)
                } else {
                    None
                };
                send_progress_report(&client, &base, &token, &job_snap, lb, speed, eta, TransferStatus::Running).await;
            }
        })
    };

    let worker_count = job.concurrency.clamp(1, 6).min(pending.lock().unwrap().len().max(1));
    let stream_url = format!("{base}/api/v1/stream/{}", job.item_id);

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
        let mgr = mgr.clone();
        let session_bytes = session_bytes.clone();
        let completed_bytes = completed_bytes.clone();
        let live_bytes = live_bytes.clone();
        let done_count = done_count.clone();
        let first_err = first_err.clone();

        handles.push(tokio::spawn(async move {
            loop {
                if ctrl.is_stopped() || first_err.lock().unwrap().is_some() {
                    break;
                }
                let next = { pending.lock().unwrap().pop_front() };
                let Some((chunk, _)) = next else { break };

                let res = download_and_verify_chunk(
                    &client,
                    &stream_url,
                    &token,
                    &chunk,
                    total_bytes,
                    &ctrl,
                    &session_bytes,
                    &live_bytes,
                    &done_count,
                    started_at,
                    &job_id,
                    &mgr,
                )
                .await;

                match res {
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

                        let persisted_b = completed_bytes.fetch_add(chunk.length, Ordering::Relaxed) + chunk.length;
                        let dc = done_count.fetch_add(1, Ordering::Relaxed) + 1;
                        let sb = session_bytes.load(Ordering::Relaxed);
                        let elapsed = started_at.elapsed().as_secs_f64().max(0.05);
                        let speed = (sb as f64 / elapsed) as u64;
                        let eta = if speed > 0 && total_bytes > persisted_b {
                            Some(((total_bytes - persisted_b) as f64 / speed as f64).ceil() as u64)
                        } else {
                            Some(0)
                        };
                        let _ = db.mark_transfer_chunk_done(&job_id, chunk.index, dc, persisted_b, speed, eta);
                    }
                    Err((err, bytes_read_in_attempt)) => {
                        // Roll back uncommitted live bytes from aborted/failed chunk so progress stays exact on resume!
                        if bytes_read_in_attempt > 0 {
                            live_bytes.fetch_sub(bytes_read_in_attempt.min(live_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                            session_bytes.fetch_sub(bytes_read_in_attempt.min(session_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                        }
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

    report_stop.store(true, Ordering::Relaxed);
    report_handle.abort();

    // Flush written completed chunks to disk immediately even on pause/failure
    {
        let f = shared_file.lock().unwrap();
        let _ = f.sync_all();
    }
    drop(shared_file);

    let persisted_now = completed_bytes.load(Ordering::Relaxed);
    if ctrl.cancel.load(Ordering::Relaxed) {
        send_progress_report(client, &base, &peer.auth_token, &job, persisted_now, 0, None, TransferStatus::Cancelled).await;
        return Err("Cancelled".into());
    }
    if ctrl.pause.load(Ordering::Relaxed) {
        let _ = db.mark_transfer_progress_only(job_id, done_count.load(Ordering::Relaxed), persisted_now);
        send_progress_report(client, &base, &peer.auth_token, &job, persisted_now, 0, None, TransferStatus::Paused).await;
        return Err("Paused".into());
    }
    let taken_err = first_err.lock().unwrap().take();
    if let Some(err) = taken_err {
        let _ = db.mark_transfer_progress_only(job_id, done_count.load(Ordering::Relaxed), persisted_now);
        send_progress_report(client, &base, &peer.auth_token, &job, persisted_now, 0, None, TransferStatus::Failed).await;
        return Err(err);
    }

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

    let dest_path = PathBuf::from(&job.dest_path);
    if let Some(parent) = dest_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::rename(&part_path, &dest_path)
        .map_err(|e| format!("STORAGE_ERROR: Could not finalize downloaded file ({e})"))?;

    let _ = index_downloaded_file(db, port, &dest_path, job.category, &job.title, &job.canonical_key);
    let _ = db.mark_transfer_completed(job_id);
    send_progress_report(client, &base, &peer.auth_token, &job, job.total_bytes, 0, Some(0), TransferStatus::Completed).await;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn download_and_verify_chunk(
    client: &reqwest::Client,
    stream_url: &str,
    token: &str,
    chunk: &TransferChunk,
    total_bytes: u64,
    ctrl: &Arc<JobControl>,
    session_bytes: &Arc<AtomicU64>,
    live_bytes: &Arc<AtomicU64>,
    done_count: &Arc<AtomicUsize>,
    started_at: Instant,
    job_id: &str,
    mgr: &Option<Arc<TransferManager>>,
) -> Result<Vec<u8>, (String, u64)> {
    let end = chunk.offset + chunk.length - 1;
    let range_val = format!("bytes={}-{}", chunk.offset, end);
    let mut last_err = String::new();

    for attempt in 0..MAX_CHUNK_RETRIES {
        if ctrl.is_stopped() {
            return Err(("Stopped".into(), 0));
        }
        let resp_res = tokio::select! {
            _ = ctrl.stopped() => return Err(("Stopped".into(), 0)),
            r = client.get(stream_url).bearer_auth(token).header(RANGE, &range_val).send() => r,
        };

        let mut received_in_attempt = 0u64;
        match resp_res {
            Ok(mut r)
                if r.status() == reqwest::StatusCode::PARTIAL_CONTENT
                    || (r.status() == reqwest::StatusCode::OK && chunk.offset == 0 && chunk.length == total_bytes) =>
            {
                let mut buf = Vec::with_capacity(chunk.length as usize);
                let mut read_failed: Option<String> = None;

                loop {
                    let next = tokio::select! {
                        _ = ctrl.stopped() => return Err(("Stopped".into(), received_in_attempt)),
                        c = tokio::time::timeout(Duration::from_secs(20), r.chunk()) => c,
                    };
                    match next {
                        Ok(Ok(Some(piece))) => {
                            let n = piece.len() as u64;
                            buf.extend_from_slice(&piece);
                            received_in_attempt += n;
                            let lb = live_bytes.fetch_add(n, Ordering::Relaxed) + n;
                            let sb = session_bytes.fetch_add(n, Ordering::Relaxed) + n;
                            if let Some(ref m) = mgr {
                                let elapsed = started_at.elapsed().as_secs_f64().max(0.05);
                                let speed = (sb as f64 / elapsed) as u64;
                                let eta = if speed > 0 && total_bytes > lb {
                                    Some(((total_bytes - lb) as f64 / speed as f64).ceil() as u64)
                                } else {
                                    None
                                };
                                m.update_live(
                                    job_id,
                                    LiveStats {
                                        downloaded_bytes: lb.min(total_bytes),
                                        completed_chunks: done_count.load(Ordering::Relaxed),
                                        speed_bps: speed,
                                        eta_seconds: eta,
                                        status: TransferStatus::Running,
                                    },
                                );
                            }
                        }
                        Ok(Ok(None)) => break,
                        Ok(Err(e)) => {
                            read_failed = Some(format!("Network read error on chunk {}: {e}", chunk.index));
                            break;
                        }
                        Err(_) => {
                            read_failed = Some(format!("Timed out reading chunk {}.", chunk.index));
                            break;
                        }
                    }
                }

                if let Some(err) = read_failed {
                    live_bytes.fetch_sub(received_in_attempt.min(live_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                    session_bytes.fetch_sub(received_in_attempt.min(session_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                    last_err = err;
                } else if buf.len() as u64 != chunk.length {
                    live_bytes.fetch_sub(received_in_attempt.min(live_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                    session_bytes.fetch_sub(received_in_attempt.min(session_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                    last_err = format!(
                        "Incomplete chunk {}: expected {} bytes, got {}.",
                        chunk.index,
                        chunk.length,
                        buf.len()
                    );
                } else if let Some(ref expected) = chunk.blake3 {
                    let actual = blake3::hash(&buf).to_hex().to_string();
                    if &actual == expected {
                        return Ok(buf);
                    }
                    live_bytes.fetch_sub(received_in_attempt.min(live_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                    session_bytes.fetch_sub(received_in_attempt.min(session_bytes.load(Ordering::Relaxed)), Ordering::Relaxed);
                    last_err = format!("CHECKSUM_MISMATCH: Chunk {} failed BLAKE3 verification.", chunk.index);
                } else {
                    return Ok(buf);
                }
            }
            Ok(r) => {
                last_err = format!("Peer returned HTTP {} for chunk {}.", r.status(), chunk.index);
            }
            Err(e) => {
                last_err = format!("Network error on chunk {}: {e}", chunk.index);
            }
        }

        if attempt + 1 < MAX_CHUNK_RETRIES && !ctrl.is_stopped() {
            let backoff_ms = 250u64 * (1u64 << attempt);
            tokio::select! {
                _ = ctrl.stopped() => return Err(("Stopped".into(), 0)),
                _ = tokio::time::sleep(Duration::from_millis(backoff_ms)) => {}
            }
        }
    }

    Err((last_err, 0))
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

    #[tokio::test]
    async fn downloads_resumes_after_partial_drop_and_matches_blake3() {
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
        let src_mgr = Arc::new(TransferManager::new());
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
            let _ = axum::serve(
                listener,
                build_router(AppState {
                    db: src_db,
                    port,
                    transfers: src_mgr,
                }),
            )
            .await;
        });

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
            direction: "download".into(),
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

        let ctrl = Arc::new(JobControl::new());
        let client = transfer_http_client();
        run_transfer_job(&dst_db, &client, 0, "tx-resume", &ctrl, None)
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

    #[test]
    fn duplicate_worker_registration_is_blocked() {
        let mgr = TransferManager::new();
        let c1 = mgr.try_register("job-1");
        assert!(c1.is_some());
        assert!(mgr.try_register("job-1").is_none());
        mgr.unregister("job-1");
        assert!(mgr.try_register("job-1").is_some());
    }
}
