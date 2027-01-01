use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_PORT: u16 = 47820;
pub const PROTOCOL_VERSION: u32 = 1;
/// Peer stays Online if any inbound OR outbound heartbeat succeeded within this window.
pub const PEER_ONLINE_TTL_MS: i64 = 18_000;

pub fn is_peer_fresh(last_seen_ms: i64, now: i64) -> bool {
    last_seen_ms > 0 && now.saturating_sub(last_seen_ms) <= PEER_ONLINE_TTL_MS
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
    Android,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Platform::Windows
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else {
            Platform::Linux
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::Android => "android",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.to_lowercase().as_str() {
            "windows" => Platform::Windows,
            "android" => Platform::Android,
            _ => Platform::Linux,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FolderCategory {
    Movies,
    Series,
    Anime,
    Personal,
}

impl FolderCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            FolderCategory::Movies => "movies",
            FolderCategory::Series => "series",
            FolderCategory::Anime => "anime",
            FolderCategory::Personal => "personal",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.to_lowercase().as_str() {
            "movies" => FolderCategory::Movies,
            "series" => FolderCategory::Series,
            "anime" => FolderCategory::Anime,
            _ => FolderCategory::Personal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, hint: Option<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            hint,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub app: String,
    pub version: String,
    pub protocol_version: u32,
    pub device_id: String,
    pub device_name: String,
    pub platform: Platform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeStatus {
    pub app: String,
    pub version: String,
    pub protocol_version: u32,
    pub device_id: String,
    pub device_name: String,
    pub platform: Platform,
    pub listen_port: u16,
    pub download_dir: String,
    pub tailscale_ip: Option<String>,
    pub lan_ips: Vec<String>,
    pub tmdb_configured: bool,
    pub peer_count: usize,
    pub online_peer_count: usize,
    pub local_item_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub platform: Platform,
    pub online: bool,
    pub last_seen_ms: i64,
    pub addresses: Vec<String>,
    pub can_host: bool,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedFolder {
    pub id: String,
    pub label: String,
    pub path: String,
    pub category: FolderCategory,
    pub item_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    pub id: String,
    pub canonical_key: String,
    pub folder_id: String,
    pub relative_path: String,
    pub title: String,
    pub category: FolderCategory,
    pub size_bytes: i64,
    pub mtime_ms: i64,
    pub fast_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    #[serde(flatten)]
    pub item: MediaItem,
    pub device_id: String,
    pub device_name: String,
    pub device_platform: Platform,
    pub online: bool,
    pub last_seen_ms: i64,
    pub is_local: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<WatchProgress>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDelta {
    pub cursor_ms: i64,
    pub items: Vec<MediaItem>,
    pub deleted_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairChallengeRequest {
    pub pin: String,
    pub peer_device_id: String,
    pub peer_device_name: String,
    pub peer_platform: Platform,
    #[serde(default)]
    pub peer_addresses: Vec<String>,
    #[serde(default)]
    pub peer_port: Option<u16>,
    #[serde(default)]
    pub peer_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairChallengeResponse {
    pub device: DeviceInfo,
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingSession {
    pub pin: String,
    pub expires_at_ms: i64,
    pub addresses: Vec<String>,
    pub port: u16,
    pub qr_payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeartbeatPayload {
    pub device_id: String,
    pub sent_at_ms: i64,
    pub catalog_updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub folders_scanned: usize,
    pub added_or_updated: usize,
    pub skipped_unchanged: usize,
    pub removed: usize,
    pub duration_ms: i64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WatchProgress {
    pub canonical_key: String,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub watched: bool,
    pub updated_at_ms: i64,
    pub updated_by_device_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub id: String,
    pub label: String,
    pub format: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSource {
    pub item_id: String,
    pub canonical_key: String,
    pub title: String,
    pub stream_url: String,
    pub subtitles: Vec<SubtitleTrack>,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub is_local: bool,
    pub device_name: String,
    pub available_external_players: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIdentity {
    pub device_id: String,
    pub device_name: String,
    pub download_dir: String,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct StoredPeer {
    pub info: DeviceInfo,
    pub auth_token: String,
    pub catalog_cursor_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferChunk {
    pub index: usize,
    pub offset: u64,
    pub length: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blake3: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferManifest {
    pub item_id: String,
    pub file_name: String,
    pub total_bytes: u64,
    pub chunk_size: usize,
    pub fast_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_blake3: Option<String>,
    pub chunks: Vec<TransferChunk>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TransferStatus {
    Queued,
    Running,
    Paused,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

impl TransferStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            TransferStatus::Queued => "queued",
            TransferStatus::Running => "running",
            TransferStatus::Paused => "paused",
            TransferStatus::Verifying => "verifying",
            TransferStatus::Completed => "completed",
            TransferStatus::Failed => "failed",
            TransferStatus::Cancelled => "cancelled",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.to_lowercase().as_str() {
            "running" => TransferStatus::Running,
            "paused" => TransferStatus::Paused,
            "verifying" => TransferStatus::Verifying,
            "completed" => TransferStatus::Completed,
            "failed" => TransferStatus::Failed,
            "cancelled" => TransferStatus::Cancelled,
            _ => TransferStatus::Queued,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferJob {
    pub id: String,
    pub item_id: String,
    pub canonical_key: String,
    pub peer_id: String,
    pub peer_name: String,
    pub file_name: String,
    pub title: String,
    pub category: FolderCategory,
    pub dest_path: String,
    pub part_path: String,
    pub total_bytes: u64,
    pub chunk_size: usize,
    pub total_chunks: usize,
    pub completed_chunks: usize,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_seconds: Option<u64>,
    pub status: TransferStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub concurrency: usize,
    pub expected_fast_hash: String,
    #[serde(default = "default_direction_download")]
    pub direction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aria2_gid: Option<String>,
}

fn default_direction_download() -> String {
    "download".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgressReport {
    pub transfer_id: String,
    pub item_id: String,
    pub title: String,
    pub file_name: String,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub speed_bps: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    pub status: TransferStatus,
    pub concurrency: usize,
}
