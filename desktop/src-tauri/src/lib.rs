use axum::{routing::get, Json, Router};
use serde::Serialize;
use std::net::SocketAddr;

pub const DEFAULT_PORT: u16 = 47820;
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub app: &'static str,
    pub version: &'static str,
    pub protocol_version: u32,
    pub device_id: String,
    pub device_name: String,
    pub platform: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeStatus {
    pub app: &'static str,
    pub version: &'static str,
    pub protocol_version: u32,
    pub device_id: String,
    pub device_name: String,
    pub platform: &'static str,
    pub listen_port: u16,
    pub download_dir: String,
    pub tmdb_configured: bool,
}

pub fn current_platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

pub fn default_download_dir() -> String {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let path = std::path::PathBuf::from(home).join("Downloads").join("muxy");
        return path.to_string_lossy().to_string();
    }
    "Downloads/muxy".to_string()
}

pub fn build_health() -> HealthResponse {
    let device_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Muxy Desktop".to_string());
    HealthResponse {
        app: "muxy",
        version: env!("CARGO_PKG_VERSION"),
        protocol_version: PROTOCOL_VERSION,
        device_id: format!("local-{}", device_name.to_lowercase().replace(' ', "-")),
        device_name,
        platform: current_platform(),
    }
}

async fn health_handler() -> Json<HealthResponse> {
    Json(build_health())
}

pub fn build_router() -> Router {
    Router::new().route("/api/v1/health", get(health_handler))
}

#[tauri::command]
fn get_node_status() -> NodeStatus {
    let health = build_health();
    let tmdb_configured = std::env::var("TMDB_API_KEY")
        .map(|v| !v.trim().is_empty() && v != "your_tmdb_api_key_here")
        .unwrap_or(false);

    NodeStatus {
        app: health.app,
        version: health.version,
        protocol_version: health.protocol_version,
        device_id: health.device_id,
        device_name: health.device_name,
        platform: health.platform,
        listen_port: DEFAULT_PORT,
        download_dir: default_download_dir(),
        tmdb_configured,
    }
}

async fn start_peer_server(port: u16) {
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {
        let _ = axum::serve(listener, build_router()).await;
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|_app| {
            let port = std::env::var("MUXY_PORT")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
                .unwrap_or(DEFAULT_PORT);
            tauri::async_runtime::spawn(start_peer_server(port));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_node_status])
        .run(tauri::generate_context!())
        .expect("error while running muxy");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_reports_protocol_v1() {
        let health = build_health();
        assert_eq!(health.app, "muxy");
        assert_eq!(health.protocol_version, 1);
    }

    #[test]
    fn default_download_dir_ends_with_muxy() {
        let dir = default_download_dir().replace('\\', "/");
        assert!(dir.ends_with("Downloads/muxy"));
    }
}
