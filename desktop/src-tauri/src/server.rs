use crate::db::Database;
use crate::media::{
    content_type_for_path, find_sidecar_subtitles, parse_byte_range, safe_resolve_path,
    subtitle_to_vtt,
};
use crate::models::{
    now_ms, ApiError, CatalogDelta, DeviceInfo, HealthResponse, HeartbeatPayload,
    PairChallengeRequest, PairChallengeResponse, Platform, SharedFolder, TransferProgressReport,
    WatchProgress, PROTOCOL_VERSION,
};
use crate::metadata::detect_image_mime;
use crate::net::local_addresses;
use crate::transfer::build_manifest;
use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rand::RngCore;
use serde::Deserialize;
use std::io::SeekFrom;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub port: u16,
    pub artwork_dir: PathBuf,
}

#[derive(Deserialize)]
struct CatalogQuery {
    #[serde(default)]
    since: i64,
}

#[derive(Deserialize)]
struct AuthQuery {
    #[serde(default)]
    token: Option<String>,
}

#[derive(Deserialize)]
struct ArtworkQuery {
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    kind: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestQuery {
    #[serde(default)]
    chunk_size: Option<usize>,
    #[serde(default)]
    hashes: Option<bool>,
}

fn error_response(status: StatusCode, code: &str, message: &str, hint: Option<&str>) -> Response {
    (
        status,
        Json(ApiError::new(code, message, hint.map(str::to_string))),
    )
        .into_response()
}

fn extract_token<'a>(headers: &'a HeaderMap, query_token: Option<&'a str>) -> Option<&'a str> {
    if let Some(raw) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(tok) = raw.strip_prefix("Bearer ").map(str::trim) {
            if !tok.is_empty() {
                return Some(tok);
            }
        }
    }
    query_token.map(str::trim).filter(|s| !s.is_empty())
}

fn authorize(state: &AppState, headers: &HeaderMap) -> Result<DeviceInfo, Response> {
    authorize_with_query(state, headers, None)
}

fn authorize_with_query(
    state: &AppState,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<DeviceInfo, Response> {
    let token = extract_token(headers, query_token).ok_or_else(|| {
        error_response(
            StatusCode::UNAUTHORIZED,
            "AUTH_EXPIRED",
            "Missing bearer token.",
            Some("Re-pair this device using a 6-digit PIN or QR code."),
        )
    })?;

    // Allow the desktop app's own loopback `<video>` / `mpv` player via local_stream_token
    if token == state.db.local_stream_token() {
        let id = state.db.get_identity(state.port);
        return Ok(DeviceInfo {
            id: id.device_id,
            name: id.device_name,
            platform: Platform::current(),
            online: true,
            last_seen_ms: now_ms(),
            addresses: Vec::new(),
            can_host: true,
            version: env!("CARGO_PKG_VERSION").into(),
        });
    }

    match state.db.find_peer_by_token(token) {
        Ok(Some(peer)) => Ok(peer),
        _ => Err(error_response(
            StatusCode::UNAUTHORIZED,
            "AUTH_EXPIRED",
            "Invalid or revoked device token.",
            Some("Re-pair this device using a 6-digit PIN or QR code."),
        )),
    }
}

fn mint_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

async fn health_handler(State(state): State<AppState>) -> Json<HealthResponse> {
    let id = state.db.get_identity(state.port);
    Json(HealthResponse {
        app: "muxy".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol_version: PROTOCOL_VERSION,
        device_id: id.device_id,
        device_name: id.device_name,
        platform: Platform::current(),
    })
}

async fn pair_challenge_handler(
    State(state): State<AppState>,
    Json(req): Json<PairChallengeRequest>,
) -> Response {
    match state.db.consume_pair_pin(&req.pin) {
        Ok(true) => {}
        _ => {
            return error_response(
                StatusCode::FORBIDDEN,
                "PAIR_CODE_INVALID",
                "Pairing code is invalid, expired, or already used.",
                Some("Generate a fresh 6-digit PIN on the host device and try again."),
            );
        }
    }

    let token = mint_token();
    let peer = DeviceInfo {
        id: req.peer_device_id,
        name: req.peer_device_name,
        platform: req.peer_platform,
        online: true,
        last_seen_ms: now_ms(),
        addresses: req.peer_addresses,
        can_host: true,
        version: req.peer_version.unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
    };

    if let Err(err) = state.db.upsert_peer(&peer, &token) {
        return error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", &err.to_string(), None);
    }

    let id = state.db.get_identity(state.port);
    let self_info = DeviceInfo {
        id: id.device_id,
        name: id.device_name,
        platform: Platform::current(),
        online: true,
        last_seen_ms: now_ms(),
        addresses: local_addresses(state.port),
        can_host: true,
        version: env!("CARGO_PKG_VERSION").into(),
    };

    (
        StatusCode::OK,
        Json(PairChallengeResponse {
            device: self_info,
            token,
        }),
    )
        .into_response()
}

async fn device_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    let id = state.db.get_identity(state.port);
    Json(DeviceInfo {
        id: id.device_id,
        name: id.device_name,
        platform: Platform::current(),
        online: true,
        last_seen_ms: now_ms(),
        addresses: local_addresses(state.port),
        can_host: true,
        version: env!("CARGO_PKG_VERSION").into(),
    })
    .into_response()
}

async fn heartbeat_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<HeartbeatPayload>,
) -> Response {
    let peer = match authorize(&state, &headers) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let _ = state.db.set_peer_status(&peer.id, true, Some(now_ms()));
    let id = state.db.get_identity(state.port);
    let _ = payload.sent_at_ms;
    Json(HeartbeatPayload {
        device_id: id.device_id.clone(),
        sent_at_ms: now_ms(),
        catalog_updated_at_ms: state.db.local_catalog_updated_at(&id.device_id),
    })
    .into_response()
}

async fn folders_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    match state.db.list_folders() {
        Ok(folders) => Json::<Vec<SharedFolder>>(folders).into_response(),
        Err(err) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", &err.to_string(), None),
    }
}

async fn catalog_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<CatalogQuery>,
) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    let id = state.db.get_identity(state.port);
    match state.db.local_catalog_delta(&id.device_id, query.since) {
        Ok(delta) => Json::<CatalogDelta>(delta).into_response(),
        Err(err) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", &err.to_string(), None),
    }
}

async fn stream_handler(
    State(state): State<AppState>,
    AxumPath(item_id): AxumPath<String>,
    Query(query): Query<AuthQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_with_query(&state, &headers, query.token.as_deref()) {
        return resp;
    }

    let id = state.db.get_identity(state.port);
    let (item, folder_root) = match state.db.resolve_local_item(&id.device_id, &item_id) {
        Ok(Some(v)) => v,
        _ => {
            return error_response(
                StatusCode::NOT_FOUND,
                "ITEM_NOT_FOUND",
                "Media item not found on this device.",
                Some("Rescan shared folders if the file was moved or renamed."),
            );
        }
    };

    let full_path = match safe_resolve_path(&folder_root, &item.relative_path) {
        Some(p) if p.is_file() => p,
        _ => {
            return error_response(
                StatusCode::NOT_FOUND,
                "ITEM_NOT_FOUND",
                "Source file is missing or inaccessible.",
                None,
            );
        }
    };

    let mut file = match File::open(&full_path).await {
        Ok(f) => f,
        Err(err) => {
            return error_response(
                StatusCode::NOT_FOUND,
                "PERMISSION_DENIED",
                &format!("Cannot open media file: {err}"),
                None,
            );
        }
    };

    let total_len = match file.metadata().await {
        Ok(m) => m.len(),
        Err(err) => {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &err.to_string(), None);
        }
    };

    let mime = content_type_for_path(&full_path);
    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());

    let (status, start, end) = match range_header {
        Some(raw) => match parse_byte_range(raw, total_len) {
            Ok((s, e)) => (StatusCode::PARTIAL_CONTENT, s, e),
            Err(_) => {
                let mut resp = error_response(
                    StatusCode::RANGE_NOT_SATISFIABLE,
                    "INVALID_RANGE",
                    "Requested byte range is outside file bounds.",
                    None,
                );
                if let Ok(v) = HeaderValue::from_str(&format!("bytes */{total_len}")) {
                    resp.headers_mut().insert(header::CONTENT_RANGE, v);
                }
                return resp;
            }
        },
        None => (StatusCode::OK, 0, total_len.saturating_sub(1)),
    };

    let length = if total_len == 0 { 0 } else { end - start + 1 };
    if start > 0 {
        if let Err(err) = file.seek(SeekFrom::Start(start)).await {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "IO_ERROR", &err.to_string(), None);
        }
    }

    // 512 KiB zero-copy stream chunks for fast LAN / Tailscale playback & transfers
    let limited = file.take(length);
    let body = Body::from_stream(StreamAdapter {
        file: limited,
        buf_size: 512 * 1024,
        spare: Vec::new(),
    });

    let mut resp = Response::new(body);
    *resp.status_mut() = status;
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Ok(v) = HeaderValue::from_str(&length.to_string()) {
        h.insert(header::CONTENT_LENGTH, v);
    }
    if status == StatusCode::PARTIAL_CONTENT {
        if let Ok(v) = HeaderValue::from_str(&format!("bytes {start}-{end}/{total_len}")) {
            h.insert(header::CONTENT_RANGE, v);
        }
    }
    resp
}

/// Zero-copy async reader -> axum Stream adapter using reusable 512 KiB buffers.
/// Transfers buffer ownership directly into `Bytes` without calling `copy_from_slice`.
struct StreamAdapter<R> {
    file: R,
    buf_size: usize,
    spare: Vec<u8>,
}

impl<R: tokio::io::AsyncRead + Unpin + Send + 'static> futures_stream_compat::Stream
    for StreamAdapter<R>
{
    type Item = Result<axum::body::Bytes, std::io::Error>;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        let mut buf = if self.spare.is_empty() {
            vec![0u8; self.buf_size]
        } else {
            std::mem::take(&mut self.spare)
        };
        let mut read_buf = tokio::io::ReadBuf::new(&mut buf);
        match std::pin::Pin::new(&mut self.file).poll_read(cx, &mut read_buf) {
            std::task::Poll::Ready(Ok(())) => {
                let n = read_buf.filled().len();
                if n == 0 {
                    std::task::Poll::Ready(None)
                } else {
                    buf.truncate(n);
                    std::task::Poll::Ready(Some(Ok(axum::body::Bytes::from(buf))))
                }
            }
            std::task::Poll::Ready(Err(e)) => std::task::Poll::Ready(Some(Err(e))),
            std::task::Poll::Pending => {
                // Keep buffer for the next poll instead of dropping & reallocating 512 KiB
                self.spare = buf;
                std::task::Poll::Pending
            }
        }
    }
}

use axum::body::HttpBody;
mod futures_stream_compat {
    pub use futures_core::Stream;
}

async fn subtitles_list_handler(
    State(state): State<AppState>,
    AxumPath(item_id): AxumPath<String>,
    Query(query): Query<AuthQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_with_query(&state, &headers, query.token.as_deref()) {
        return resp;
    }
    let id = state.db.get_identity(state.port);
    let Some((item, folder_root)) = state.db.resolve_local_item(&id.device_id, &item_id).ok().flatten() else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "Media item not found.", None);
    };
    let Some(path) = safe_resolve_path(&folder_root, &item.relative_path) else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "File missing.", None);
    };
    Json(find_sidecar_subtitles(&path)).into_response()
}

async fn subtitle_vtt_handler(
    State(state): State<AppState>,
    AxumPath((item_id, sub_id)): AxumPath<(String, String)>,
    Query(query): Query<AuthQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_with_query(&state, &headers, query.token.as_deref()) {
        return resp;
    }
    let id = state.db.get_identity(state.port);
    let Some((item, folder_root)) = state.db.resolve_local_item(&id.device_id, &item_id).ok().flatten() else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "Media item not found.", None);
    };
    let Some(path) = safe_resolve_path(&folder_root, &item.relative_path) else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "File missing.", None);
    };
    let Some(track) = find_sidecar_subtitles(&path).into_iter().find(|t| t.id == sub_id) else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "Subtitle track not found.", None);
    };
    match subtitle_to_vtt(std::path::Path::new(&track.path)) {
        Ok(vtt) => {
            let mut resp = vtt.into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/vtt; charset=utf-8"),
            );
            resp
        }
        Err(err) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "SUBTITLE_ERROR", &err, None),
    }
}

async fn progress_sync_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(incoming): Json<Vec<WatchProgress>>,
) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    match state.db.merge_progress_lww(&incoming) {
        Ok(merged) => Json(merged).into_response(),
        Err(err) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", &err.to_string(), None),
    }
}

async fn transfer_manifest_handler(
    State(state): State<AppState>,
    AxumPath(item_id): AxumPath<String>,
    Query(query): Query<ManifestQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    let id = state.db.get_identity(state.port);
    let Some((item, folder_root)) = state
        .db
        .resolve_local_item(&id.device_id, &item_id)
        .ok()
        .flatten()
    else {
        return error_response(
            StatusCode::NOT_FOUND,
            "ITEM_NOT_FOUND",
            "Media item not found on this device.",
            Some("Rescan shared folders if the file was moved or renamed."),
        );
    };
    let Some(full_path) = safe_resolve_path(&folder_root, &item.relative_path) else {
        return error_response(
            StatusCode::NOT_FOUND,
            "ITEM_NOT_FOUND",
            "Source file path is missing or invalid.",
            None,
        );
    };
    if !full_path.is_file() {
        return error_response(
            StatusCode::NOT_FOUND,
            "ITEM_NOT_FOUND",
            "Source file no longer exists on disk.",
            None,
        );
    }

    let file_name = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&item.title)
        .to_string();
    let fast_hash = item.fast_hash.clone();
    let chunk_size = query.chunk_size;
    let force_hashes = query.hashes;
    let item_id_clone = item.id.clone();

    let result = tokio::task::spawn_blocking(move || {
        build_manifest(
            &item_id_clone,
            &file_name,
            &full_path,
            &fast_hash,
            chunk_size,
            force_hashes,
        )
    })
    .await;

    match result {
        Ok(Ok(manifest)) => Json(manifest).into_response(),
        Ok(Err(err)) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "IO_ERROR",
            &format!("Could not compute transfer manifest: {err}"),
            None,
        ),
        Err(err) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "IO_ERROR",
            &err.to_string(),
            None,
        ),
    }
}

async fn transfer_report_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(report): Json<TransferProgressReport>,
) -> Response {
    let peer = match authorize(&state, &headers) {
        Ok(p) => p,
        Err(resp) => return resp,
    };
    let _ = state.db.upsert_upload_job(&peer.id, &peer.name, &report);
    StatusCode::NO_CONTENT.into_response()
}

async fn artwork_handler(
    State(state): State<AppState>,
    AxumPath(item_id): AxumPath<String>,
    Query(query): Query<ArtworkQuery>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authorize_with_query(&state, &headers, query.token.as_deref()) {
        return resp;
    }
    let kind = query.kind.as_deref().unwrap_or("poster");
    let Some(file_name) = state.db.resolve_artwork_file(&item_id, kind).ok().flatten() else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "Artwork not cached.", None);
    };
    // Prevent path traversal from DB filename
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return error_response(StatusCode::BAD_REQUEST, "INVALID_PATH", "Invalid artwork path.", None);
    }
    let full = state.artwork_dir.join(&file_name);
    let Ok(bytes) = tokio::fs::read(&full).await else {
        return error_response(StatusCode::NOT_FOUND, "ITEM_NOT_FOUND", "Artwork file missing.", None);
    };
    let mime = detect_image_mime(&bytes);
    let mut resp = Response::new(Body::from(bytes));
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=86400"));
    resp
}

async fn tmdb_key_config_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    let key = crate::metadata::resolve_tmdb_api_key(&state.db);
    Json(serde_json::json!({ "tmdbApiKey": key })).into_response()
}

async fn shared_metadata_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(resp) = authorize(&state, &headers) {
        return resp;
    }
    match state.db.list_shared_metadata() {
        Ok(list) => Json(list).into_response(),
        Err(err) => error_response(StatusCode::INTERNAL_SERVER_ERROR, "DB_ERROR", &err.to_string(), None),
    }
}

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let _ = std::marker::PhantomData::<fn() -> Body>;
    fn _check<B: HttpBody>() {}

    Router::new()
        .route("/api/v1/health", get(health_handler))
        .route("/api/v1/pair/challenge", post(pair_challenge_handler))
        .route("/api/v1/device", get(device_handler))
        .route("/api/v1/heartbeat", post(heartbeat_handler))
        .route("/api/v1/folders", get(folders_handler))
        .route("/api/v1/catalog", get(catalog_handler))
        .route("/api/v1/config/tmdb-key", get(tmdb_key_config_handler))
        .route("/api/v1/metadata/shared", get(shared_metadata_handler))
        .route("/api/v1/artwork/:item_id", get(artwork_handler))
        .route("/api/v1/stream/:item_id", get(stream_handler))
        .route("/api/v1/transfer/manifest/:item_id", get(transfer_manifest_handler))
        .route("/api/v1/transfers/report", post(transfer_report_handler))
        .route("/api/v1/subtitles/:item_id", get(subtitles_list_handler))
        .route("/api/v1/subtitles/:item_id/:sub_id", get(subtitle_vtt_handler))
        .route("/api/v1/progress/sync", post(progress_sync_handler))
        .layer(cors)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FolderCategory, MediaItem};

    #[tokio::test]
    async fn streams_exact_byte_ranges_and_enforces_auth() {
        let dir = std::env::temp_dir().join(format!("muxy_stream_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("clip.mp4");
        let payload: Vec<u8> = (0u8..=255).cycle().take(1024).collect();
        std::fs::write(&file_path, &payload).unwrap();

        let db = Arc::new(Database::open_in_memory().unwrap());
        let id = db.get_identity(0);
        let folder = db
            .add_folder("Clips", &dir.to_string_lossy(), FolderCategory::Personal)
            .unwrap();
        let item = MediaItem {
            id: "vid-1".into(),
            canonical_key: "hash:vid1".into(),
            folder_id: folder.id,
            relative_path: "clip.mp4".into(),
            title: "Clip".into(),
            category: FolderCategory::Personal,
            size_bytes: payload.len() as i64,
            mtime_ms: 1,
            fast_hash: "vid1".into(),
            container: Some("mp4".into()),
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
        db.apply_scan_changes(&id.device_id, &[item], &[]).unwrap();

        let art_dir = dir.join("artwork");
        std::fs::create_dir_all(&art_dir).unwrap();
        let fake_jpg: Vec<u8> = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F'];
        std::fs::write(art_dir.join("vid-1_thumb.jpg"), &fake_jpg).unwrap();
        db.upsert_media_metadata(&crate::models::MediaMetadata {
            item_id: "vid-1".into(),
            display_title: Some("Clip".into()),
            tmdb_id: None,
            anilist_id: None,
            year: None,
            season: None,
            episode: None,
            rating: None,
            overview: None,
            genres: Vec::new(),
            poster_file: None,
            backdrop_file: None,
            thumb_file: Some("vid-1_thumb.jpg".into()),
            poster_url: None,
            backdrop_url: None,
            thumb_url: None,
            match_source: "local".into(),
            locked: false,
            updated_at_ms: now_ms(),
        })
        .unwrap();

        let token = db.local_stream_token();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let router = build_router(AppState {
            db: db.clone(),
            port,
            artwork_dir: art_dir,
        });
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let client = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{port}");

        // 1. Missing token -> 401
        let unauth = client.get(format!("{base}/api/v1/stream/vid-1")).send().await.unwrap();
        assert_eq!(unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

        // 2. Partial byte range via query token -> 206 byte-exact match
        let range_resp = client
            .get(format!("{base}/api/v1/stream/vid-1?token={token}"))
            .header("Range", "bytes=100-299")
            .send()
            .await
            .unwrap();
        assert_eq!(range_resp.status(), reqwest::StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            range_resp.headers().get("content-range").unwrap().to_str().unwrap(),
            "bytes 100-299/1024"
        );
        let body = range_resp.bytes().await.unwrap();
        assert_eq!(&body[..], &payload[100..300]);

        // 3. Invalid range -> 416
        let bad_range = client
            .get(format!("{base}/api/v1/stream/vid-1?token={token}"))
            .header("Range", "bytes=5000-6000")
            .send()
            .await
            .unwrap();
        assert_eq!(bad_range.status(), reqwest::StatusCode::RANGE_NOT_SATISFIABLE);

        // 4. Progress sync round-trip
        let p = WatchProgress {
            canonical_key: "hash:vid1".into(),
            position_ms: 12_345,
            duration_ms: 60_000,
            watched: false,
            updated_at_ms: now_ms(),
            updated_by_device_id: "peer-x".into(),
        };
        let sync_resp = client
            .post(format!("{base}/api/v1/progress/sync"))
            .bearer_auth(&token)
            .json(&vec![p])
            .send()
            .await
            .unwrap();
        assert_eq!(sync_resp.status(), reqwest::StatusCode::OK);
        let synced: Vec<WatchProgress> = sync_resp.json().await.unwrap();
        assert_eq!(synced.len(), 1);
        assert_eq!(synced[0].position_ms, 12_345);

        // 5. Artwork endpoint enforces auth and returns cached JPEG bytes
        let art_unauth = client.get(format!("{base}/api/v1/artwork/vid-1?kind=thumb")).send().await.unwrap();
        assert_eq!(art_unauth.status(), reqwest::StatusCode::UNAUTHORIZED);
        let art_ok = client
            .get(format!("{base}/api/v1/artwork/vid-1?kind=thumb&token={token}"))
            .send()
            .await
            .unwrap();
        assert_eq!(art_ok.status(), reqwest::StatusCode::OK);
        assert_eq!(art_ok.headers().get("content-type").unwrap().to_str().unwrap(), "image/jpeg");
        assert_eq!(&art_ok.bytes().await.unwrap()[..], &fake_jpg[..]);

        server_task.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
