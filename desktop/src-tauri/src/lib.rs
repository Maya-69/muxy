mod db;
mod models;
mod net;
mod scanner;
mod server;

use db::Database;
use models::{
    now_ms, CatalogEntry, DeviceInfo, FolderCategory, NodeStatus, PairingSession, Platform,
    ScanReport, SharedFolder, DEFAULT_PORT, PROTOCOL_VERSION,
};
use net::{detect_lan_ips, detect_tailscale_ip, local_addresses, pair_with_remote, ping_all_peers};
use rand::Rng;
use server::{build_router, AppState};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{Manager, State};

pub struct ManagedCore {
    pub db: Arc<Database>,
    pub port: u16,
}

fn db_file_path(app: &tauri::App) -> PathBuf {
    let base = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("muxy"));
    base.join("muxy.sqlite")
}

#[tauri::command]
fn get_node_status(core: State<'_, ManagedCore>) -> Result<NodeStatus, String> {
    let id = core.db.get_identity(core.port);
    let peers = core.db.list_peers().map_err(|e| e.to_string())?;
    let online_peer_count = peers.iter().filter(|p| p.info.online).count();
    let tmdb_configured = std::env::var("TMDB_API_KEY")
        .map(|v| !v.trim().is_empty() && v != "your_tmdb_api_key_here")
        .unwrap_or(false);

    Ok(NodeStatus {
        app: "muxy".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol_version: PROTOCOL_VERSION,
        device_id: id.device_id.clone(),
        device_name: id.device_name,
        platform: Platform::current(),
        listen_port: core.port,
        download_dir: id.download_dir,
        tailscale_ip: detect_tailscale_ip(),
        lan_ips: detect_lan_ips(),
        tmdb_configured,
        peer_count: peers.len(),
        online_peer_count,
        local_item_count: core.db.local_item_count(&id.device_id),
    })
}

#[tauri::command]
fn list_folders(core: State<'_, ManagedCore>) -> Result<Vec<SharedFolder>, String> {
    core.db.list_folders().map_err(|e| e.to_string())
}

#[tauri::command]
fn add_folder(
    core: State<'_, ManagedCore>,
    label: String,
    path: String,
    category: FolderCategory,
) -> Result<SharedFolder, String> {
    let folder = core
        .db
        .add_folder(&label, &path, category)
        .map_err(|e| e.to_string())?;
    let _ = run_scan(&core.db, core.port);
    Ok(folder)
}

#[tauri::command]
fn remove_folder(core: State<'_, ManagedCore>, folder_id: String) -> Result<(), String> {
    core.db.remove_folder(&folder_id).map_err(|e| e.to_string())
}

fn run_scan(db: &Database, port: u16) -> Result<ScanReport, String> {
    let start = Instant::now();
    let identity = db.get_identity(port);
    let folders = db.list_folders().map_err(|e| e.to_string())?;
    let mut report = scanner::empty_report();

    for folder in &folders {
        let existing = db
            .existing_folder_index(&folder.id)
            .map_err(|e| e.to_string())?;
        let (upserts, removed_ids, skipped, errors) = scanner::scan_folder(folder, &existing);
        db.apply_scan_changes(&identity.device_id, &upserts, &removed_ids)
            .map_err(|e| e.to_string())?;

        report.folders_scanned += 1;
        report.added_or_updated += upserts.len();
        report.skipped_unchanged += skipped;
        report.removed += removed_ids.len();
        report.errors.extend(errors);
    }

    report.duration_ms = start.elapsed().as_millis() as i64;
    Ok(report)
}

#[tauri::command]
async fn scan_folders(core: State<'_, ManagedCore>) -> Result<ScanReport, String> {
    let db = core.db.clone();
    let port = core.port;
    tauri::async_runtime::spawn_blocking(move || run_scan(&db, port))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_catalog(core: State<'_, ManagedCore>) -> Result<Vec<CatalogEntry>, String> {
    let identity = core.db.get_identity(core.port);
    core.db
        .merged_catalog(&identity)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_peers(core: State<'_, ManagedCore>) -> Result<Vec<DeviceInfo>, String> {
    let peers = core.db.list_peers().map_err(|e| e.to_string())?;
    Ok(peers.into_iter().map(|p| p.info).collect())
}

#[tauri::command]
fn create_pairing_session(core: State<'_, ManagedCore>) -> Result<PairingSession, String> {
    let pin_num: u32 = rand::thread_rng().gen_range(0..1_000_000);
    let pin = format!("{pin_num:06}");
    let expires_at_ms = now_ms() + 5 * 60 * 1000;
    core.db
        .create_pair_pin(&pin, expires_at_ms)
        .map_err(|e| e.to_string())?;

    let id = core.db.get_identity(core.port);
    let addresses = local_addresses(core.port);
    let qr_payload = serde_json::json!({
        "app": "muxy",
        "v": PROTOCOL_VERSION,
        "deviceId": id.device_id,
        "deviceName": id.device_name,
        "pin": pin,
        "addresses": addresses,
        "port": core.port,
        "expiresAtMs": expires_at_ms,
    })
    .to_string();

    Ok(PairingSession {
        pin,
        expires_at_ms,
        addresses,
        port: core.port,
        qr_payload,
    })
}

#[tauri::command]
async fn pair_with_peer(
    core: State<'_, ManagedCore>,
    address: String,
    pin: String,
) -> Result<DeviceInfo, String> {
    pair_with_remote(core.db.clone(), core.port, &address, &pin).await
}

#[tauri::command]
fn remove_peer(core: State<'_, ManagedCore>, peer_id: String) -> Result<(), String> {
    core.db.remove_peer(&peer_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn ping_peers(core: State<'_, ManagedCore>) -> Result<Vec<DeviceInfo>, String> {
    ping_all_peers(core.db.clone(), core.port).await;
    let peers = core.db.list_peers().map_err(|e| e.to_string())?;
    Ok(peers.into_iter().map(|p| p.info).collect())
}

#[tauri::command]
fn set_device_name(core: State<'_, ManagedCore>, name: String) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Device name cannot be empty.".into());
    }
    core.db
        .set_meta("device_name", trimmed)
        .map_err(|e| e.to_string())
}

async fn start_peer_server(db: Arc<Database>, port: u16) {
    let state = AppState { db, port };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {
        let _ = axum::serve(listener, build_router(state)).await;
    }
}

async fn start_heartbeat_loop(db: Arc<Database>, port: u16) {
    let mut interval = tokio::time::interval(Duration::from_secs(15));
    loop {
        interval.tick().await;
        ping_all_peers(db.clone(), port).await;
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let port = std::env::var("MUXY_PORT")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
                .unwrap_or(DEFAULT_PORT);

            let db_path = db_file_path(app);
            let db = Arc::new(Database::open(&db_path).expect("failed to initialize muxy SQLite database"));

            app.manage(ManagedCore {
                db: db.clone(),
                port,
            });

            tauri::async_runtime::spawn(start_peer_server(db.clone(), port));
            tauri::async_runtime::spawn(start_heartbeat_loop(db, port));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_node_status,
            list_folders,
            add_folder,
            remove_folder,
            scan_folders,
            list_catalog,
            list_peers,
            create_pairing_session,
            pair_with_peer,
            remove_peer,
            ping_peers,
            set_device_name,
        ])
        .run(tauri::generate_context!())
        .expect("error while running muxy");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_constants_match_protocol_v1() {
        assert_eq!(DEFAULT_PORT, 47820);
        assert_eq!(PROTOCOL_VERSION, 1);
    }
}
