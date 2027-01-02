mod aria2;
mod db;
mod media;
mod metadata;
mod models;
mod mpv;
mod net;
mod parser;
mod scanner;
mod server;
mod share;
mod transfer;

use db::Database;
use media::{detect_external_players, find_sidecar_subtitles, is_watched, launch_external_player, safe_resolve_path};
use models::{
    now_ms, CatalogEntry, DeviceInfo, EnrichReport, FolderCategory, MetadataCandidate,
    MpvState, MuxySettings, NodeStatus, PairingSession, Platform, PlaybackSource, ScanReport,
    ShareLink, ShareProvider, ShareProviderInfo, SharedFolder, SubtitleTrack, TransferJob,
    WatchProgress, DEFAULT_PORT, PROTOCOL_VERSION,
};
use mpv::MpvController;
use net::{
    detect_lan_ips, detect_tailscale_ip, local_addresses, normalize_base_url, pair_with_remote,
    ping_all_peers,
};
use rand::Rng;
use server::{build_router, AppState};
use share::ShareManager;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State, WindowEvent};
use transfer::TransferManager;

pub struct ManagedCore {
    pub db: Arc<Database>,
    pub port: u16,
    pub transfers: Arc<TransferManager>,
    pub mpv: Arc<MpvController>,
    pub shares: Arc<ShareManager>,
    pub app_data_dir: PathBuf,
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
    let tmdb_configured = metadata::resolve_tmdb_api_key(&core.db).is_some();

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
    let report = tauri::async_runtime::spawn_blocking(move || run_scan(&db, port))
        .await
        .map_err(|e| e.to_string())??;

    // Kick off non-blocking metadata enrichment & personal video thumbnailing after scan
    if core.db.get_advanced_settings().auto_enrich_on_scan {
        let bg_db = core.db.clone();
        let bg_data_dir = core.app_data_dir.clone();
        tauri::async_runtime::spawn(async move {
            let _ = metadata::enrich_local_library(&bg_db, &bg_data_dir, port, false).await;
        });
    }
    Ok(report)
}

#[tauri::command]
fn get_settings(core: State<'_, ManagedCore>) -> Result<MuxySettings, String> {
    let id = core.db.get_identity(core.port);
    let stored = core
        .db
        .get_meta("tmdb_api_key")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let env_set = std::env::var("TMDB_API_KEY")
        .map(|v| !v.trim().is_empty() && v != "your_tmdb_api_key_here")
        .unwrap_or(false);
    let resolved = metadata::resolve_tmdb_api_key(&core.db).is_some();
    let tmdb_source = if stored {
        "settings"
    } else if env_set {
        "env"
    } else if resolved {
        "env_local"
    } else {
        "none"
    };

    Ok(MuxySettings {
        device_name: id.device_name,
        download_dir: id.download_dir,
        default_download_dir: db::default_download_dir(),
        tmdb_configured: resolved,
        tmdb_source: tmdb_source.into(),
        ffmpeg_available: metadata::find_ffmpeg().is_some(),
        advanced: core.db.get_advanced_settings(),
    })
}

#[tauri::command]
fn set_download_dir(core: State<'_, ManagedCore>, path: String) -> Result<String, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Download directory cannot be empty.".into());
    }
    std::fs::create_dir_all(trimmed)
        .map_err(|e| format!("Could not create download directory: {e}"))?;
    core.db
        .set_meta("download_dir", trimmed)
        .map_err(|e| e.to_string())?;
    Ok(trimmed.to_string())
}

#[tauri::command]
fn reset_download_dir(core: State<'_, ManagedCore>) -> Result<String, String> {
    let def = db::default_download_dir();
    let _ = std::fs::create_dir_all(&def);
    core.db
        .set_meta("download_dir", &def)
        .map_err(|e| e.to_string())?;
    Ok(def)
}

#[tauri::command]
fn save_advanced_settings(
    core: State<'_, ManagedCore>,
    settings: models::AdvancedSettings,
) -> Result<models::AdvancedSettings, String> {
    if !settings.download_dir.trim().is_empty() {
        std::fs::create_dir_all(settings.download_dir.trim())
            .map_err(|e| format!("Invalid download directory: {e}"))?;
    }
    core.db
        .save_advanced_settings(&settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reset_advanced_settings(
    core: State<'_, ManagedCore>,
) -> Result<models::AdvancedSettings, String> {
    core.db
        .reset_advanced_settings()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_tmdb_api_key(core: State<'_, ManagedCore>, api_key: String) -> Result<(), String> {
    let trimmed = api_key.trim();
    core.db
        .set_meta("tmdb_api_key", trimmed)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn enrich_metadata(
    core: State<'_, ManagedCore>,
    force: Option<bool>,
) -> Result<EnrichReport, String> {
    Ok(metadata::enrich_local_library(
        &core.db,
        &core.app_data_dir,
        core.port,
        force.unwrap_or(false),
    )
    .await)
}

#[tauri::command]
async fn search_metadata_matches(
    core: State<'_, ManagedCore>,
    query: String,
    category: FolderCategory,
    year: Option<i32>,
) -> Result<Vec<MetadataCandidate>, String> {
    metadata::search_candidates(&core.db, &query, category, year).await
}

#[tauri::command]
async fn apply_metadata_match(
    core: State<'_, ManagedCore>,
    item_id: String,
    candidate: MetadataCandidate,
    season: Option<i32>,
    episode: Option<i32>,
) -> Result<(), String> {
    metadata::apply_candidate(
        &core.db,
        &core.app_data_dir,
        &item_id,
        &candidate,
        season,
        episode,
        true,
    )
    .await?;
    Ok(())
}

#[tauri::command]
fn clear_metadata_match(core: State<'_, ManagedCore>, item_id: String) -> Result<(), String> {
    core.db
        .clear_media_metadata(&item_id)
        .map_err(|e| e.to_string())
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

#[tauri::command]
async fn get_playback_source(
    core: State<'_, ManagedCore>,
    item_id: String,
    device_id: String,
) -> Result<PlaybackSource, String> {
    let identity = core.db.get_identity(core.port);
    let players = detect_external_players();

    if device_id == identity.device_id {
        let (item, folder_root) = core
            .db
            .resolve_local_item(&identity.device_id, &item_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "ITEM_NOT_FOUND: Item no longer exists locally.".to_string())?;
        let full = safe_resolve_path(&folder_root, &item.relative_path)
            .ok_or_else(|| "ITEM_NOT_FOUND: File path is invalid.".to_string())?;
        let token = core.db.local_stream_token();
        let stream_url = format!(
            "http://127.0.0.1:{}/api/v1/stream/{}?token={token}",
            core.port, item.id
        );
        let subtitles = find_sidecar_subtitles(&full);
        let prog = core
            .db
            .get_progress(&item.canonical_key)
            .map_err(|e| e.to_string())?;
        return Ok(PlaybackSource {
            item_id: item.id,
            canonical_key: item.canonical_key,
            title: item.title,
            stream_url,
            subtitles,
            position_ms: prog.as_ref().map(|p| p.position_ms).unwrap_or(0),
            duration_ms: prog.as_ref().map(|p| p.duration_ms).unwrap_or(0),
            is_local: true,
            device_name: identity.device_name,
            available_external_players: players,
        });
    }

    // Remote peer playback source
    let peer = core
        .db
        .find_peer_by_id(&device_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "DEVICE_OFFLINE: Remote device is not paired.".to_string())?;
    if !peer.info.online {
        return Err(format!(
            "DEVICE_OFFLINE: {} is currently offline.",
            peer.info.name
        ));
    }
    let addr = peer
        .info
        .addresses
        .first()
        .ok_or_else(|| "DEVICE_OFFLINE: No reachable address for peer.".to_string())?;
    let base = normalize_base_url(addr);
    let stream_url = format!("{base}/api/v1/stream/{item_id}?token={}", peer.auth_token);

    let entry = core
        .db
        .merged_catalog(&identity)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|e| e.item.id == item_id && e.device_id == device_id)
        .ok_or_else(|| "ITEM_NOT_FOUND: Item not found in peer catalog.".to_string())?;

    // Short timeout so playback opens instantaneously without stalling on slow peers
    let subtitles: Vec<SubtitleTrack> = match net::http_client()
        .get(format!("{base}/api/v1/subtitles/{item_id}?token={}", peer.auth_token))
        .timeout(std::time::Duration::from_millis(800))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let prog = core
        .db
        .get_progress(&entry.item.canonical_key)
        .map_err(|e| e.to_string())?;

    Ok(PlaybackSource {
        item_id,
        canonical_key: entry.item.canonical_key,
        title: entry.item.title,
        stream_url,
        subtitles,
        position_ms: prog.as_ref().map(|p| p.position_ms).unwrap_or(0),
        duration_ms: prog.as_ref().map(|p| p.duration_ms).unwrap_or(0),
        is_local: false,
        device_name: peer.info.name,
        available_external_players: players,
    })
}

#[tauri::command]
fn save_watch_progress(
    core: State<'_, ManagedCore>,
    canonical_key: String,
    position_ms: i64,
    duration_ms: i64,
) -> Result<WatchProgress, String> {
    let identity = core.db.get_identity(core.port);
    let record = WatchProgress {
        canonical_key,
        position_ms: position_ms.max(0),
        duration_ms: duration_ms.max(0),
        watched: is_watched(position_ms.max(0), duration_ms.max(0)),
        updated_at_ms: now_ms(),
        updated_by_device_id: identity.device_id,
    };
    core.db
        .upsert_progress_lww(&record)
        .map_err(|e| e.to_string())?;
    Ok(record)
}

#[tauri::command]
fn open_external_player(
    player: String,
    stream_url: String,
    start_ms: i64,
    title: String,
) -> Result<(), String> {
    launch_external_player(&player, &stream_url, start_ms, &title)
}

#[tauri::command]
async fn get_peer_folders(
    core: State<'_, ManagedCore>,
    peer_id: String,
) -> Result<Vec<SharedFolder>, String> {
    let peer = core
        .db
        .find_peer_by_id(&peer_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Peer not found.".to_string())?;
    let Some(addr) = peer.info.addresses.first() else {
        return Ok(Vec::new());
    };
    let base = normalize_base_url(addr);
    match net::http_client()
        .get(format!("{base}/api/v1/folders"))
        .bearer_auth(&peer.auth_token)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => Ok(resp.json().await.unwrap_or_default()),
        Ok(resp) => Err(format!("Peer returned HTTP {}", resp.status().as_u16())),
        Err(e) => Err(format!("Could not reach {}: {e}", peer.info.name)),
    }
}

#[tauri::command]
async fn mpv_play(
    core: State<'_, ManagedCore>,
    item_id: String,
    device_id: String,
) -> Result<MpvState, String> {
    let source = get_playback_source(core.clone(), item_id, device_id).await?;
    core.mpv.start(core.db.clone(), core.port, source)
}

#[tauri::command]
fn mpv_status(core: State<'_, ManagedCore>) -> MpvState {
    core.mpv.current_state()
}

#[tauri::command]
fn mpv_command(
    core: State<'_, ManagedCore>,
    action: String,
    value: Option<serde_json::Value>,
) -> Result<MpvState, String> {
    core.mpv.command(&core.db, core.port, &action, value)
}

#[tauri::command]
fn get_local_stream_token(core: State<'_, ManagedCore>) -> String {
    core.db.local_stream_token()
}

#[tauri::command]
fn list_transfers(core: State<'_, ManagedCore>) -> Result<Vec<TransferJob>, String> {
    core.transfers.list_all_transfers(&core.db)
}

#[tauri::command]
async fn enqueue_transfer(
    core: State<'_, ManagedCore>,
    item_id: String,
    device_id: String,
) -> Result<TransferJob, String> {
    core.transfers
        .enqueue(core.db.clone(), core.port, &item_id, &device_id)
        .await
}

#[tauri::command]
async fn pause_transfer(core: State<'_, ManagedCore>, job_id: String) -> Result<(), String> {
    core.transfers.pause(&core.db, &job_id).await
}

#[tauri::command]
async fn resume_transfer(core: State<'_, ManagedCore>, job_id: String) -> Result<(), String> {
    core.transfers.resume(&core.db, &job_id).await
}

#[tauri::command]
async fn cancel_transfer(core: State<'_, ManagedCore>, job_id: String) -> Result<(), String> {
    core.transfers.cancel(&core.db, &job_id).await
}

#[tauri::command]
async fn remove_transfer(core: State<'_, ManagedCore>, job_id: String) -> Result<(), String> {
    core.transfers.remove(&core.db, &job_id).await
}

async fn start_peer_server(db: Arc<Database>, port: u16, artwork_dir: PathBuf) {
    let state = AppState {
        db,
        port,
        artwork_dir,
    };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    if let Ok(listener) = tokio::net::TcpListener::bind(addr).await {
        let _ = axum::serve(listener, build_router(state)).await;
    }
}

async fn start_heartbeat_loop(db: Arc<Database>, port: u16) {
    let mut interval = tokio::time::interval(Duration::from_secs(5));
    loop {
        interval.tick().await;
        ping_all_peers(db.clone(), port).await;
    }
}

async fn start_transfer_poll_loop(db: Arc<Database>, transfers: Arc<TransferManager>, port: u16) {
    let mut interval = tokio::time::interval(Duration::from_millis(500));
    loop {
        interval.tick().await;
        transfers.sync_once(&db, port).await;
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
            let app_data_dir = db_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| std::env::temp_dir().join("muxy"));
            eprintln!("[muxy] opening DB at {}", db_path.display());
            let db = Arc::new(Database::open(&db_path).expect("failed to initialize muxy SQLite database"));
            if let Ok(recovered) = db.recover_interrupted_transfers() {
                if recovered > 0 {
                    eprintln!("[muxy] recovered {recovered} interrupted transfer(s) as paused");
                }
            }
            let transfers = Arc::new(TransferManager::new(&app_data_dir));

            let art_dir = metadata::artwork_dir(&app_data_dir);
            let _ = std::fs::create_dir_all(&art_dir);
            let mpv_ctrl = Arc::new(MpvController::new(&app_data_dir));
            let share_mgr = Arc::new(ShareManager::new());

            app.manage(ManagedCore {
                db: db.clone(),
                port,
                transfers: transfers.clone(),
                mpv: mpv_ctrl,
                shares: share_mgr,
                app_data_dir: app_data_dir.clone(),
            });

            eprintln!("[muxy] spawning peer server on 0.0.0.0:{port}");
            tauri::async_runtime::spawn(start_peer_server(db.clone(), port, art_dir));
            tauri::async_runtime::spawn(start_heartbeat_loop(db.clone(), port));
            tauri::async_runtime::spawn(start_transfer_poll_loop(db, transfers, port));

            // System tray so background transfers and peer hosting keep running when minimized
            let tray_ok = (|| -> tauri::Result<()> {
                let show_item = MenuItem::with_id(app, "show", "Open Muxy", true, None::<&str>)?;
                let quit_item = MenuItem::with_id(app, "quit", "Quit Muxy", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show_item, &quit_item])?;
                let mut builder = TrayIconBuilder::new()
                    .menu(&menu)
                    .tooltip("Muxy — Running in background")
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.unminimize();
                                let _ = w.set_focus();
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            if let Some(w) = tray.app_handle().get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.unminimize();
                                let _ = w.set_focus();
                            }
                        }
                    });
                if let Some(icon) = app.default_window_icon() {
                    builder = builder.icon(icon.clone());
                }
                builder.build(app)?;
                Ok(())
            })()
            .is_ok();

            let windows = app.webview_windows();
            eprintln!("[muxy] webview_windows count = {} (tray_ok={tray_ok})", windows.len());
            if let Some(win) = windows.get("main") {
                eprintln!("[muxy] main window found; visible={:?} title={:?}", win.is_visible(), win.title());
                if tray_ok {
                    let win_clone = win.clone();
                    win.on_window_event(move |event| {
                        if let WindowEvent::CloseRequested { api, .. } = event {
                            api.prevent_close();
                            let _ = win_clone.hide();
                        }
                    });
                }
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.center();
                let _ = win.set_focus();
            } else {
                eprintln!("[muxy] ERROR: main window not found in app.webview_windows()");
            }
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
            get_playback_source,
            save_watch_progress,
            open_external_player,
            mpv_play,
            mpv_status,
            mpv_command,
            get_peer_folders,
            get_local_stream_token,
            list_transfers,
            enqueue_transfer,
            pause_transfer,
            resume_transfer,
            cancel_transfer,
            remove_transfer,
            get_settings,
            set_download_dir,
            reset_download_dir,
            save_advanced_settings,
            reset_advanced_settings,
            set_tmdb_api_key,
            enrich_metadata,
            search_metadata_matches,
            apply_metadata_match,
            clear_metadata_match,
            get_share_providers,
            create_share_link,
            list_share_links,
            revoke_share_link,
            delete_share_link,
            stop_share_tunnel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running muxy");
}

#[tauri::command]
fn get_share_providers(core: State<'_, ManagedCore>) -> Vec<ShareProviderInfo> {
    core.shares.detect_providers(core.port)
}

#[tauri::command]
async fn create_share_link(
    core: State<'_, ManagedCore>,
    item_id: String,
    provider: ShareProvider,
    expiry_hours: i64,
    allow_download: bool,
    pin: Option<String>,
) -> Result<ShareLink, String> {
    let db = core.db.clone();
    let shares = core.shares.clone();
    let port = core.port;
    tokio::task::spawn_blocking(move || {
        let id = db.get_identity(port);
        let (item, _folder_root) = db
            .resolve_local_item(&id.device_id, &item_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                "Only files stored on this device can be shared via a public link. Download the file here first or share it from its host device."
                    .to_string()
            })?;

        let base_url = shares.ensure_tunnel(provider, port)?;
        let token = share::mint_share_token();
        let clamped_hours = expiry_hours.clamp(1, 24 * 30);
        let now = now_ms();
        let clean_pin = pin
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let pin_hash = clean_pin.as_deref().map(|p| share::hash_pin(&token, p));
        let file_name = std::path::Path::new(&item.relative_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&item.title)
            .to_string();

        let link = ShareLink {
            token: token.clone(),
            item_id: item.id,
            owner_device_id: id.device_id,
            title: item.title,
            file_name,
            size_bytes: item.size_bytes,
            allow_download,
            has_pin: pin_hash.is_some(),
            provider,
            public_url: Some(format!("{}/s/{token}", base_url.trim_end_matches('/'))),
            created_at_ms: now,
            expires_at_ms: now + clamped_hours * 3_600_000,
            revoked: false,
            view_count: 0,
            last_accessed_ms: None,
        };
        db.insert_share_link(&link, pin_hash.as_deref())
            .map_err(|e| e.to_string())?;
        Ok(link)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_share_links(core: State<'_, ManagedCore>) -> Result<Vec<ShareLink>, String> {
    core.db.list_share_links().map_err(|e| e.to_string())
}

#[tauri::command]
fn revoke_share_link(core: State<'_, ManagedCore>, token: String) -> Result<(), String> {
    let provider = core
        .db
        .get_share_link(&token)
        .map_err(|e| e.to_string())?
        .map(|s| s.link.provider);
    core.db.revoke_share_link(&token).map_err(|e| e.to_string())?;
    if let Some(p) = provider {
        if core.db.count_active_shares_by_provider(p) == 0 {
            let _ = core.shares.stop_tunnel(p);
        }
    }
    Ok(())
}

#[tauri::command]
fn delete_share_link(core: State<'_, ManagedCore>, token: String) -> Result<(), String> {
    core.db.delete_share_link(&token).map_err(|e| e.to_string())
}

#[tauri::command]
fn stop_share_tunnel(core: State<'_, ManagedCore>, provider: ShareProvider) -> Result<(), String> {
    core.shares.stop_tunnel(provider)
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
