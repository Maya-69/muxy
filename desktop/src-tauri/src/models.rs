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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overview: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_source: Option<String>,
    #[serde(default)]
    pub metadata_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaMetadata {
    pub item_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmdb_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anilist_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overview: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb_url: Option<String>,
    pub match_source: String,
    pub locked: bool,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataCandidate {
    pub source: String,
    pub external_id: i64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overview: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichReport {
    pub enriched: usize,
    pub thumbnails: usize,
    pub skipped: usize,
    pub tmdb_key_missing: bool,
    pub ffmpeg_available: bool,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedSettings {
    pub download_dir: String,
    /// 0 = Auto (2 on LAN, 4 on Tailscale/WAN); 1..=16 = manual override
    pub transfer_streams: u32,
    /// HTTP 206 streaming chunk hint in KiB (64..=4096, default 512)
    pub stream_chunk_kib: u32,
    /// Peer presence heartbeat interval in seconds (5..=60, default 10)
    pub heartbeat_secs: u32,
    /// mpv hardware decoding mode: "auto-safe" | "auto" | "no"
    pub mpv_hwdec: String,
    /// Optional space-separated extra CLI flags passed to mpv
    pub mpv_extra_args: String,
    /// Automatically play next episode when current ends
    pub auto_play_next: bool,
    /// Automatically run artwork & metadata fetch after folder scan
    pub auto_enrich_on_scan: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxySettings {
    pub device_name: String,
    pub download_dir: String,
    pub default_download_dir: String,
    pub tmdb_configured: bool,
    pub tmdb_source: String,
    pub ffmpeg_available: bool,
    pub advanced: AdvancedSettings,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvTrack {
    pub id: i64,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codec: Option<String>,
    pub selected: bool,
    pub external: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvChapter {
    pub index: usize,
    pub title: String,
    pub time_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvState {
    pub running: bool,
    pub mpv_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream_url: Option<String>,
    pub paused: bool,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub sub_delay: f64,
    pub audio_delay: f64,
    pub hwdec: String,
    pub audio_tracks: Vec<MpvTrack>,
    pub sub_tracks: Vec<MpvTrack>,
    pub chapters: Vec<MpvChapter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl MpvState {
    pub fn idle() -> Self {
        Self {
            running: false,
            mpv_available: false,
            item_id: None,
            canonical_key: None,
            title: None,
            device_name: None,
            stream_url: None,
            paused: false,
            position_sec: 0.0,
            duration_sec: 0.0,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            sub_delay: 0.0,
            audio_delay: 0.0,
            hwdec: "auto-safe".into(),
            audio_tracks: Vec::new(),
            sub_tracks: Vec::new(),
            chapters: Vec::new(),
            error: None,
        }
    }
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShareProvider {
    TailscaleFunnel,
    Zrok,
    LocalLan,
}

impl ShareProvider {
    pub fn as_str(&self) -> &'static str {
        match self {
            ShareProvider::TailscaleFunnel => "tailscale_funnel",
            ShareProvider::Zrok => "zrok",
            ShareProvider::LocalLan => "local_lan",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.to_lowercase().as_str() {
            "zrok" => ShareProvider::Zrok,
            "local_lan" | "lan" | "tailnet" => ShareProvider::LocalLan,
            _ => ShareProvider::TailscaleFunnel,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareProviderInfo {
    pub id: ShareProvider,
    pub name: String,
    pub available: bool,
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareLink {
    pub token: String,
    pub item_id: String,
    pub owner_device_id: String,
    pub title: String,
    pub file_name: String,
    pub size_bytes: i64,
    pub allow_download: bool,
    pub has_pin: bool,
    pub provider: ShareProvider,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    pub created_at_ms: i64,
    pub expires_at_ms: i64,
    pub revoked: bool,
    pub view_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_accessed_ms: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct StoredShareLink {
    pub link: ShareLink,
    pub pin_hash: Option<String>,
}
