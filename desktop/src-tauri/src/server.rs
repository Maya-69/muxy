use crate::db::Database;
use crate::models::{
    now_ms, ApiError, CatalogDelta, DeviceInfo, HealthResponse, HeartbeatPayload,
    PairChallengeRequest, PairChallengeResponse, Platform, SharedFolder, PROTOCOL_VERSION,
};
use crate::net::local_addresses;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rand::RngCore;
use serde::Deserialize;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub port: u16,
}

#[derive(Deserialize)]
struct CatalogQuery {
    #[serde(default)]
    since: i64,
}

fn error_response(status: StatusCode, code: &str, message: &str, hint: Option<&str>) -> Response {
    (
        status,
        Json(ApiError::new(code, message, hint.map(str::to_string))),
    )
        .into_response()
}

fn extract_bearer(headers: &HeaderMap) -> Option<&str> {
    let raw = headers.get("authorization")?.to_str().ok()?;
    raw.strip_prefix("Bearer ").map(str::trim)
}

fn authorize(state: &AppState, headers: &HeaderMap) -> Result<DeviceInfo, Response> {
    let token = extract_bearer(headers).ok_or_else(|| {
        error_response(
            StatusCode::UNAUTHORIZED,
            "AUTH_EXPIRED",
            "Missing bearer token.",
            Some("Re-pair this device using a 6-digit PIN or QR code."),
        )
    })?;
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

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/api/v1/health", get(health_handler))
        .route("/api/v1/pair/challenge", post(pair_challenge_handler))
        .route("/api/v1/device", get(device_handler))
        .route("/api/v1/heartbeat", post(heartbeat_handler))
        .route("/api/v1/folders", get(folders_handler))
        .route("/api/v1/catalog", get(catalog_handler))
        .layer(cors)
        .with_state(state)
}
