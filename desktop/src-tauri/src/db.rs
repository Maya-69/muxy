use crate::models::{
    is_peer_fresh, now_ms, CatalogDelta, CatalogEntry, DeviceInfo, FolderCategory, LocalIdentity,
    MediaItem, MediaMetadata, Platform, ShareLink, ShareProvider, SharedFolder, StoredPeer,
    StoredShareLink, TransferChunk, TransferJob, TransferProgressReport, TransferStatus,
    WatchProgress, DEFAULT_PORT,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS folders (
                id TEXT PRIMARY KEY,
                label TEXT NOT NULL,
                path TEXT NOT NULL UNIQUE,
                category TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS items (
                id TEXT PRIMARY KEY,
                owner_device_id TEXT NOT NULL,
                canonical_key TEXT NOT NULL,
                folder_id TEXT NOT NULL,
                relative_path TEXT NOT NULL,
                title TEXT NOT NULL,
                category TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                mtime_ms INTEGER NOT NULL,
                fast_hash TEXT NOT NULL,
                container TEXT,
                updated_at_ms INTEGER NOT NULL,
                deleted INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_items_owner ON items(owner_device_id, deleted);
            CREATE INDEX IF NOT EXISTS idx_items_updated ON items(updated_at_ms);

            CREATE TABLE IF NOT EXISTS peers (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                platform TEXT NOT NULL,
                addresses_json TEXT NOT NULL,
                auth_token TEXT NOT NULL,
                online INTEGER NOT NULL DEFAULT 0,
                last_seen_ms INTEGER NOT NULL,
                catalog_cursor_ms INTEGER NOT NULL DEFAULT 0,
                version TEXT NOT NULL DEFAULT '0.1.0-alpha.1',
                can_host INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS pair_sessions (
                pin TEXT PRIMARY KEY,
                expires_at_ms INTEGER NOT NULL,
                used INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS watch_progress (
                canonical_key TEXT PRIMARY KEY,
                position_ms INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                watched INTEGER NOT NULL DEFAULT 0,
                updated_at_ms INTEGER NOT NULL,
                updated_by_device_id TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS transfer_jobs (
                id TEXT PRIMARY KEY,
                item_id TEXT NOT NULL,
                canonical_key TEXT NOT NULL,
                peer_id TEXT NOT NULL,
                peer_name TEXT NOT NULL,
                file_name TEXT NOT NULL,
                title TEXT NOT NULL,
                category TEXT NOT NULL,
                dest_path TEXT NOT NULL,
                part_path TEXT NOT NULL,
                total_bytes INTEGER NOT NULL,
                chunk_size INTEGER NOT NULL,
                total_chunks INTEGER NOT NULL DEFAULT 0,
                completed_chunks INTEGER NOT NULL DEFAULT 0,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                speed_bps INTEGER NOT NULL DEFAULT 0,
                eta_seconds INTEGER,
                status TEXT NOT NULL,
                error TEXT,
                created_at_ms INTEGER NOT NULL,
                updated_at_ms INTEGER NOT NULL,
                concurrency INTEGER NOT NULL DEFAULT 2,
                expected_fast_hash TEXT NOT NULL DEFAULT '',
                direction TEXT NOT NULL DEFAULT 'download',
                aria2_gid TEXT
            );

            CREATE TABLE IF NOT EXISTS transfer_chunks (
                job_id TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                offset_bytes INTEGER NOT NULL,
                length_bytes INTEGER NOT NULL,
                expected_blake3 TEXT,
                done INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (job_id, chunk_index),
                FOREIGN KEY (job_id) REFERENCES transfer_jobs(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS media_metadata (
                item_id TEXT PRIMARY KEY,
                display_title TEXT,
                tmdb_id INTEGER,
                anilist_id INTEGER,
                year INTEGER,
                season INTEGER,
                episode INTEGER,
                rating REAL,
                overview TEXT,
                genres_json TEXT NOT NULL DEFAULT '[]',
                poster_file TEXT,
                backdrop_file TEXT,
                thumb_file TEXT,
                poster_url TEXT,
                backdrop_url TEXT,
                thumb_url TEXT,
                match_source TEXT NOT NULL DEFAULT 'parsed',
                locked INTEGER NOT NULL DEFAULT 0,
                updated_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS share_links (
                token TEXT PRIMARY KEY,
                item_id TEXT NOT NULL,
                owner_device_id TEXT NOT NULL,
                title TEXT NOT NULL,
                file_name TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                allow_download INTEGER NOT NULL DEFAULT 0,
                pin_hash TEXT,
                provider TEXT NOT NULL DEFAULT 'tailscale_funnel',
                public_url TEXT,
                created_at_ms INTEGER NOT NULL,
                expires_at_ms INTEGER NOT NULL,
                revoked INTEGER NOT NULL DEFAULT 0,
                view_count INTEGER NOT NULL DEFAULT 0,
                last_accessed_ms INTEGER
            );
            ",
        )?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate_columns();
        db.ensure_identity()?;
        Ok(db)
    }

    fn migrate_columns(&self) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "ALTER TABLE transfer_jobs ADD COLUMN direction TEXT NOT NULL DEFAULT 'download'",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE transfer_jobs ADD COLUMN aria2_gid TEXT",
            [],
        );
        let _ = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS media_metadata (
                item_id TEXT PRIMARY KEY,
                display_title TEXT,
                tmdb_id INTEGER,
                anilist_id INTEGER,
                year INTEGER,
                season INTEGER,
                episode INTEGER,
                rating REAL,
                overview TEXT,
                genres_json TEXT NOT NULL DEFAULT '[]',
                poster_file TEXT,
                backdrop_file TEXT,
                thumb_file TEXT,
                poster_url TEXT,
                backdrop_url TEXT,
                thumb_url TEXT,
                match_source TEXT NOT NULL DEFAULT 'parsed',
                locked INTEGER NOT NULL DEFAULT 0,
                updated_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS share_links (
                token TEXT PRIMARY KEY,
                item_id TEXT NOT NULL,
                owner_device_id TEXT NOT NULL,
                title TEXT NOT NULL,
                file_name TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                allow_download INTEGER NOT NULL DEFAULT 0,
                pin_hash TEXT,
                provider TEXT NOT NULL DEFAULT 'tailscale_funnel',
                public_url TEXT,
                created_at_ms INTEGER NOT NULL,
                expires_at_ms INTEGER NOT NULL,
                revoked INTEGER NOT NULL DEFAULT 0,
                view_count INTEGER NOT NULL DEFAULT 0,
                last_accessed_ms INTEGER
            );",
        );
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        let tmp = std::env::temp_dir().join(format!("muxy_db_{}.sqlite", Uuid::new_v4()));
        drop(conn);
        Self::open(&tmp)
    }

    fn ensure_identity(&self) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let existing: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key='device_id'", [], |r| r.get(0))
            .optional()?;
        if existing.is_none() {
            let id = format!("mx-{}", Uuid::new_v4().simple());
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('device_id', ?1)",
                params![id],
            )?;
        }

        let name_exists: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key='device_name'", [], |r| r.get(0))
            .optional()?;
        if name_exists.is_none() {
            let host = std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "Muxy Desktop".to_string());
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('device_name', ?1)",
                params![host],
            )?;
        }

        let dl_exists: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key='download_dir'", [], |r| r.get(0))
            .optional()?;
        if dl_exists.is_none() {
            let dl = default_download_dir();
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('download_dir', ?1)",
                params![dl],
            )?;
        }

        let local_tok_exists: Option<String> = conn
            .query_row("SELECT value FROM meta WHERE key='local_stream_token'", [], |r| r.get(0))
            .optional()?;
        if local_tok_exists.is_none() {
            let tok = format!("loc-{}", Uuid::new_v4().simple());
            conn.execute(
                "INSERT INTO meta (key, value) VALUES ('local_stream_token', ?1)",
                params![tok],
            )?;
        }
        Ok(())
    }

    pub fn local_stream_token(&self) -> String {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT value FROM meta WHERE key='local_stream_token'",
            [],
            |r| r.get(0),
        )
        .unwrap_or_default()
    }

    pub fn get_identity(&self, port: u16) -> LocalIdentity {
        let conn = self.conn.lock().unwrap();
        let get = |k: &str, fallback: &str| -> String {
            conn.query_row("SELECT value FROM meta WHERE key=?1", params![k], |r| r.get(0))
                .unwrap_or_else(|_| fallback.to_string())
        };
        LocalIdentity {
            device_id: get("device_id", "mx-unknown"),
            device_name: get("device_name", "Muxy Desktop"),
            download_dir: get("download_dir", &default_download_dir()),
            port,
        }
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0))
            .ok()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn add_folder(&self, label: &str, path: &str, category: FolderCategory) -> rusqlite::Result<SharedFolder> {
        let conn = self.conn.lock().unwrap();
        let normalized = path.trim().to_string();
        let display_label = if label.trim().is_empty() {
            Path::new(&normalized)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Shared Folder")
                .to_string()
        } else {
            label.trim().to_string()
        };
        let id = format!("fld-{}", &Uuid::new_v4().simple().to_string()[..12]);
        conn.execute(
            "INSERT INTO folders (id, label, path, category, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(path) DO UPDATE SET label=excluded.label, category=excluded.category",
            params![id, display_label, normalized, category.as_str(), now_ms()],
        )?;
        let (stored_id, stored_label, stored_cat): (String, String, String) = conn.query_row(
            "SELECT id, label, category FROM folders WHERE path=?1",
            params![normalized],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        Ok(SharedFolder {
            id: stored_id,
            label: stored_label,
            path: normalized,
            category: FolderCategory::from_str_lossy(&stored_cat),
            item_count: 0,
        })
    }

    pub fn remove_folder(&self, folder_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let ts = now_ms();
        conn.execute(
            "UPDATE items SET deleted=1, updated_at_ms=?1 WHERE folder_id=?2",
            params![ts, folder_id],
        )?;
        conn.execute("DELETE FROM folders WHERE id=?1", params![folder_id])?;
        Ok(())
    }

    pub fn list_folders(&self) -> rusqlite::Result<Vec<SharedFolder>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT f.id, f.label, f.path, f.category,
                    (SELECT COUNT(*) FROM items i WHERE i.folder_id=f.id AND i.deleted=0)
             FROM folders f ORDER BY f.created_at_ms ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let cat: String = r.get(3)?;
            Ok(SharedFolder {
                id: r.get(0)?,
                label: r.get(1)?,
                path: r.get(2)?,
                category: FolderCategory::from_str_lossy(&cat),
                item_count: r.get::<_, i64>(4)? as usize,
            })
        })?;
        rows.collect()
    }

    pub fn existing_folder_index(&self, folder_id: &str) -> rusqlite::Result<HashMap<String, (i64, i64, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT relative_path, size_bytes, mtime_ms, fast_hash FROM items WHERE folder_id=?1 AND deleted=0",
        )?;
        let mut map = HashMap::new();
        let rows = stmt.query_map(params![folder_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?))
        })?;
        for row in rows {
            let (rel, size, mtime, hash) = row?;
            map.insert(rel, (size, mtime, hash));
        }
        Ok(map)
    }

    pub fn apply_scan_changes(&self, owner_device_id: &str, upserts: &[MediaItem], removed_ids: &[String]) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        for item in upserts {
            tx.execute(
                "INSERT INTO items (
                    id, owner_device_id, canonical_key, folder_id, relative_path, title,
                    category, size_bytes, mtime_ms, fast_hash, container, updated_at_ms, deleted
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0)
                ON CONFLICT(id) DO UPDATE SET
                    canonical_key=excluded.canonical_key,
                    title=excluded.title,
                    category=excluded.category,
                    size_bytes=excluded.size_bytes,
                    mtime_ms=excluded.mtime_ms,
                    fast_hash=excluded.fast_hash,
                    container=excluded.container,
                    updated_at_ms=excluded.updated_at_ms,
                    deleted=0",
                params![
                    item.id,
                    owner_device_id,
                    item.canonical_key,
                    item.folder_id,
                    item.relative_path,
                    item.title,
                    item.category.as_str(),
                    item.size_bytes,
                    item.mtime_ms,
                    item.fast_hash,
                    item.container,
                    item.updated_at_ms,
                ],
            )?;
        }
        let ts = now_ms();
        for id in removed_ids {
            tx.execute(
                "UPDATE items SET deleted=1, updated_at_ms=?1 WHERE id=?2 AND owner_device_id=?3",
                params![ts, id, owner_device_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn local_catalog_delta(&self, owner_device_id: &str, since_ms: i64) -> rusqlite::Result<CatalogDelta> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                    i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms, i.deleted,
                    m.display_title, m.tmdb_id, m.anilist_id, m.year, m.season, m.episode,
                    m.rating, m.overview, m.genres_json, m.poster_file, m.backdrop_file,
                    m.thumb_file, m.match_source, m.locked, m.updated_at_ms
             FROM items i
             LEFT JOIN media_metadata m ON m.item_id = i.id
             WHERE i.owner_device_id=?1 AND (i.updated_at_ms>?2 OR COALESCE(m.updated_at_ms, 0)>?2)
             ORDER BY MAX(i.updated_at_ms, COALESCE(m.updated_at_ms, 0)) ASC",
        )?;
        let mut items = Vec::new();
        let mut deleted_ids = Vec::new();
        let mut max_ts = since_ms;

        let rows = stmt.query_map(params![owner_device_id, since_ms], |r| {
            let id: String = r.get(0)?;
            let cat: String = r.get(5)?;
            let item_updated_at_ms: i64 = r.get(10)?;
            let deleted: i64 = r.get(11)?;
            let raw_title: String = r.get(4)?;
            let display_title: Option<String> = r.get(12)?;
            let tmdb_id: Option<i64> = r.get(13)?;
            let anilist_id: Option<i64> = r.get(14)?;
            let year: Option<i32> = r.get(15)?;
            let season: Option<i32> = r.get(16)?;
            let episode: Option<i32> = r.get(17)?;
            let rating: Option<f64> = r.get(18)?;
            let overview: Option<String> = r.get(19)?;
            let genres_json: Option<String> = r.get(20)?;
            let poster_file: Option<String> = r.get(21)?;
            let backdrop_file: Option<String> = r.get(22)?;
            let thumb_file: Option<String> = r.get(23)?;
            let match_source: Option<String> = r.get(24)?;
            let locked: Option<i64> = r.get(25)?;
            let meta_updated_at_ms: Option<i64> = r.get(26)?;

            let effective_ts = item_updated_at_ms.max(meta_updated_at_ms.unwrap_or(0));
            let genres: Vec<String> = genres_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_default();
            let poster_url = poster_file.map(|_| format!("/api/v1/artwork/{id}?kind=poster"));
            let backdrop_url = backdrop_file.map(|_| format!("/api/v1/artwork/{id}?kind=backdrop"));
            let thumbnail_url = thumb_file.map(|_| format!("/api/v1/artwork/{id}?kind=thumb"));

            Ok((
                MediaItem {
                    id,
                    canonical_key: r.get(1)?,
                    folder_id: r.get(2)?,
                    relative_path: r.get(3)?,
                    title: display_title.filter(|s| !s.trim().is_empty()).unwrap_or(raw_title),
                    category: FolderCategory::from_str_lossy(&cat),
                    size_bytes: r.get(6)?,
                    mtime_ms: r.get(7)?,
                    fast_hash: r.get(8)?,
                    container: r.get(9)?,
                    updated_at_ms: effective_ts,
                    year,
                    season,
                    episode,
                    tmdb_id,
                    anilist_id,
                    rating,
                    overview,
                    genres,
                    poster_url,
                    backdrop_url,
                    thumbnail_url,
                    match_source,
                    metadata_locked: locked.unwrap_or(0) != 0,
                },
                deleted != 0,
            ))
        })?;
        for row in rows {
            let (item, deleted) = row?;
            if item.updated_at_ms > max_ts {
                max_ts = item.updated_at_ms;
            }
            if deleted {
                deleted_ids.push(item.id);
            } else {
                items.push(item);
            }
        }
        Ok(CatalogDelta {
            cursor_ms: max_ts,
            items,
            deleted_ids,
        })
    }

    pub fn merged_catalog(&self, local_id: &LocalIdentity) -> rusqlite::Result<Vec<CatalogEntry>> {
        let local_tok = self.local_stream_token();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                    i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms,
                    i.owner_device_id,
                    p.name, p.platform, p.online, p.last_seen_ms, p.addresses_json, p.auth_token,
                    w.position_ms, w.duration_ms, w.watched, w.updated_at_ms, w.updated_by_device_id,
                    m.display_title, m.tmdb_id, m.anilist_id, m.year, m.season, m.episode,
                    m.rating, m.overview, m.genres_json, m.poster_file, m.backdrop_file,
                    m.thumb_file, m.poster_url, m.backdrop_url, m.thumb_url, m.match_source, m.locked
             FROM items i
             LEFT JOIN peers p ON p.id = i.owner_device_id
             LEFT JOIN watch_progress w ON w.canonical_key = i.canonical_key
             LEFT JOIN media_metadata m ON m.item_id = i.id
             WHERE i.deleted = 0
             ORDER BY COALESCE(m.display_title, i.title) COLLATE NOCASE ASC",
        )?;
        let now = now_ms();
        let rows = stmt.query_map([], |r| {
            let item_id: String = r.get(0)?;
            let cat: String = r.get(5)?;
            let owner_id: String = r.get(11)?;
            let is_local = owner_id == local_id.device_id;
            let p_name: Option<String> = r.get(12)?;
            let p_plat: Option<String> = r.get(13)?;
            let p_online: Option<i64> = r.get(14)?;
            let p_seen: Option<i64> = r.get(15)?;
            let p_addrs_json: Option<String> = r.get(16)?;
            let p_token: Option<String> = r.get(17)?;
            let canonical_key: String = r.get(1)?;
            let prog_pos: Option<i64> = r.get(18)?;
            let progress = prog_pos.map(|position_ms| WatchProgress {
                canonical_key: canonical_key.clone(),
                position_ms,
                duration_ms: r.get(19).unwrap_or(0),
                watched: r.get::<_, i64>(20).unwrap_or(0) != 0,
                updated_at_ms: r.get(21).unwrap_or(0),
                updated_by_device_id: r.get(22).unwrap_or_default(),
            });

            let raw_title: String = r.get(4)?;
            let display_title: Option<String> = r.get(23)?;
            let tmdb_id: Option<i64> = r.get(24)?;
            let anilist_id: Option<i64> = r.get(25)?;
            let year: Option<i32> = r.get(26)?;
            let season: Option<i32> = r.get(27)?;
            let episode: Option<i32> = r.get(28)?;
            let rating: Option<f64> = r.get(29)?;
            let overview: Option<String> = r.get(30)?;
            let genres_json: Option<String> = r.get(31)?;
            let poster_file: Option<String> = r.get(32)?;
            let backdrop_file: Option<String> = r.get(33)?;
            let thumb_file: Option<String> = r.get(34)?;
            let remote_poster_url: Option<String> = r.get(35)?;
            let remote_backdrop_url: Option<String> = r.get(36)?;
            let remote_thumb_url: Option<String> = r.get(37)?;
            let match_source: Option<String> = r.get(38)?;
            let locked: Option<i64> = r.get(39)?;

            let genres: Vec<String> = genres_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_default();

            let peer_addrs: Vec<String> = p_addrs_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_default();
            let first_peer_addr = peer_addrs.first().map(String::as_str);

            let resolve_art = |local_file: Option<String>, remote_url: Option<String>, kind: &str| -> Option<String> {
                // Always prefer locally cached artwork file first (works for both local AND remote items enriched here!)
                if local_file.is_some() {
                    return Some(format!(
                        "http://127.0.0.1:{}/api/v1/artwork/{}?kind={}&token={}",
                        local_id.port, item_id, kind, local_tok
                    ));
                }
                if !is_local {
                    return resolve_peer_artwork_url(remote_url, first_peer_addr, p_token.as_deref());
                }
                None
            };

            let poster_url = resolve_art(poster_file, remote_poster_url, "poster");
            let backdrop_url = resolve_art(backdrop_file, remote_backdrop_url, "backdrop");
            let thumbnail_url = resolve_art(thumb_file, remote_thumb_url, "thumb");

            Ok(CatalogEntry {
                item: MediaItem {
                    id: item_id,
                    canonical_key,
                    folder_id: r.get(2)?,
                    relative_path: r.get(3)?,
                    title: display_title.filter(|s| !s.trim().is_empty()).unwrap_or(raw_title),
                    category: FolderCategory::from_str_lossy(&cat),
                    size_bytes: r.get(6)?,
                    mtime_ms: r.get(7)?,
                    fast_hash: r.get(8)?,
                    container: r.get(9)?,
                    updated_at_ms: r.get(10)?,
                    year,
                    season,
                    episode,
                    tmdb_id,
                    anilist_id,
                    rating,
                    overview,
                    genres,
                    poster_url,
                    backdrop_url,
                    thumbnail_url,
                    match_source,
                    metadata_locked: locked.unwrap_or(0) != 0,
                },
                device_id: owner_id,
                device_name: if is_local {
                    local_id.device_name.clone()
                } else {
                    p_name.unwrap_or_else(|| "Unknown Device".into())
                },
                device_platform: if is_local {
                    Platform::current()
                } else {
                    Platform::from_str_lossy(p_plat.as_deref().unwrap_or("linux"))
                },
                online: if is_local {
                    true
                } else {
                    let seen = p_seen.unwrap_or(0);
                    p_online.unwrap_or(0) != 0 && is_peer_fresh(seen, now)
                },
                last_seen_ms: if is_local {
                    now
                } else {
                    p_seen.unwrap_or(0)
                },
                is_local,
                progress,
            })
        })?;
        rows.collect()
    }

    pub fn local_item_count(&self, owner_device_id: &str) -> usize {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM items WHERE owner_device_id=?1 AND deleted=0",
            params![owner_device_id],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize
    }

    pub fn local_catalog_updated_at(&self, owner_device_id: &str) -> i64 {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT COALESCE(MAX(updated_at_ms), 0) FROM items WHERE owner_device_id=?1",
            params![owner_device_id],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
    }

    pub fn create_pair_pin(&self, pin: &str, expires_at_ms: i64) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM pair_sessions WHERE expires_at_ms < ?1 OR used = 1",
            params![now_ms()],
        )?;
        conn.execute(
            "INSERT INTO pair_sessions (pin, expires_at_ms, used) VALUES (?1, ?2, 0)",
            params![pin, expires_at_ms],
        )?;
        Ok(())
    }

    pub fn consume_pair_pin(&self, pin: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        let updated = conn.execute(
            "UPDATE pair_sessions SET used=1 WHERE pin=?1 AND used=0 AND expires_at_ms>=?2",
            params![pin.trim(), now_ms()],
        )?;
        Ok(updated > 0)
    }

    pub fn upsert_peer(&self, info: &DeviceInfo, auth_token: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let addrs = serde_json::to_string(&info.addresses).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO peers (id, name, platform, addresses_json, auth_token, online, last_seen_ms, version, can_host)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
                name=excluded.name,
                platform=excluded.platform,
                addresses_json=excluded.addresses_json,
                auth_token=excluded.auth_token,
                online=excluded.online,
                last_seen_ms=excluded.last_seen_ms,
                version=excluded.version,
                can_host=excluded.can_host",
            params![
                info.id,
                info.name,
                info.platform.as_str(),
                addrs,
                auth_token,
                if info.online { 1 } else { 0 },
                info.last_seen_ms,
                info.version,
                if info.can_host { 1 } else { 0 },
            ],
        )?;
        Ok(())
    }

    pub fn list_peers(&self) -> rusqlite::Result<Vec<StoredPeer>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, platform, addresses_json, auth_token, online, last_seen_ms,
                    catalog_cursor_ms, version, can_host
             FROM peers ORDER BY online DESC, name COLLATE NOCASE ASC",
        )?;
        let now = now_ms();
        let rows = stmt.query_map([], |r| {
            let plat: String = r.get(2)?;
            let addrs_json: String = r.get(3)?;
            let addresses: Vec<String> = serde_json::from_str(&addrs_json).unwrap_or_default();
            let last_seen_ms: i64 = r.get(6)?;
            let raw_online = r.get::<_, i64>(5)? != 0;
            Ok(StoredPeer {
                info: DeviceInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    platform: Platform::from_str_lossy(&plat),
                    addresses,
                    online: raw_online && is_peer_fresh(last_seen_ms, now),
                    last_seen_ms,
                    version: r.get(8)?,
                    can_host: r.get::<_, i64>(9)? != 0,
                },
                auth_token: r.get(4)?,
                catalog_cursor_ms: r.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn find_peer_by_token(&self, token: &str) -> rusqlite::Result<Option<DeviceInfo>> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT id, name, platform, addresses_json, online, last_seen_ms, version, can_host
                 FROM peers WHERE auth_token=?1",
                params![token],
                |r| {
                    let plat: String = r.get(2)?;
                    let addrs_json: String = r.get(3)?;
                    Ok(DeviceInfo {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        platform: Platform::from_str_lossy(&plat),
                        addresses: serde_json::from_str(&addrs_json).unwrap_or_default(),
                        online: r.get::<_, i64>(4)? != 0,
                        last_seen_ms: r.get(5)?,
                        version: r.get(6)?,
                        can_host: r.get::<_, i64>(7)? != 0,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn set_peer_status(&self, peer_id: &str, online: bool, last_seen_ms: Option<i64>) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        if let Some(seen) = last_seen_ms {
            conn.execute(
                "UPDATE peers SET online=?1, last_seen_ms=?2 WHERE id=?3",
                params![if online { 1 } else { 0 }, seen, peer_id],
            )?;
        } else {
            conn.execute(
                "UPDATE peers SET online=?1 WHERE id=?2",
                params![if online { 1 } else { 0 }, peer_id],
            )?;
        }
        Ok(())
    }

    /// Marks peer offline only if no inbound/outbound heartbeat arrived within PEER_ONLINE_TTL_MS.
    /// Prevents outgoing probes to non-hosting phones from clobbering active inbound heartbeats.
    pub fn mark_peer_offline_if_stale(&self, peer_id: &str) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        let cutoff = now_ms() - crate::models::PEER_ONLINE_TTL_MS;
        let changed = conn.execute(
            "UPDATE peers SET online=0 WHERE id=?1 AND last_seen_ms < ?2",
            params![peer_id, cutoff],
        )?;
        Ok(changed > 0)
    }

    pub fn set_peer_cursor(&self, peer_id: &str, cursor_ms: i64) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE peers SET catalog_cursor_ms=?1 WHERE id=?2",
            params![cursor_ms, peer_id],
        )?;
        Ok(())
    }

    pub fn remove_peer(&self, peer_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM items WHERE owner_device_id=?1", params![peer_id])?;
        conn.execute("DELETE FROM peers WHERE id=?1", params![peer_id])?;
        Ok(())
    }

    pub fn resolve_local_item(&self, local_device_id: &str, item_id: &str) -> rusqlite::Result<Option<(MediaItem, String)>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                    i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms, f.path
             FROM items i
             INNER JOIN folders f ON f.id = i.folder_id
             WHERE i.id=?1 AND i.owner_device_id=?2 AND i.deleted=0",
            params![item_id, local_device_id],
            |r| {
                let cat: String = r.get(5)?;
                Ok((
                    MediaItem {
                        id: r.get(0)?,
                        canonical_key: r.get(1)?,
                        folder_id: r.get(2)?,
                        relative_path: r.get(3)?,
                        title: r.get(4)?,
                        category: FolderCategory::from_str_lossy(&cat),
                        size_bytes: r.get(6)?,
                        mtime_ms: r.get(7)?,
                        fast_hash: r.get(8)?,
                        container: r.get(9)?,
                        updated_at_ms: r.get(10)?,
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
                    },
                    r.get::<_, String>(11)?,
                ))
            },
        )
        .optional()
    }

    pub fn find_peer_by_id(&self, peer_id: &str) -> rusqlite::Result<Option<StoredPeer>> {
        Ok(self.list_peers()?.into_iter().find(|p| p.info.id == peer_id))
    }

    pub fn get_progress(&self, canonical_key: &str) -> rusqlite::Result<Option<WatchProgress>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT canonical_key, position_ms, duration_ms, watched, updated_at_ms, updated_by_device_id
             FROM watch_progress WHERE canonical_key=?1",
            params![canonical_key],
            |r| {
                Ok(WatchProgress {
                    canonical_key: r.get(0)?,
                    position_ms: r.get(1)?,
                    duration_ms: r.get(2)?,
                    watched: r.get::<_, i64>(3)? != 0,
                    updated_at_ms: r.get(4)?,
                    updated_by_device_id: r.get(5)?,
                })
            },
        )
        .optional()
    }

    pub fn all_progress(&self) -> rusqlite::Result<Vec<WatchProgress>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT canonical_key, position_ms, duration_ms, watched, updated_at_ms, updated_by_device_id
             FROM watch_progress ORDER BY updated_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(WatchProgress {
                canonical_key: r.get(0)?,
                position_ms: r.get(1)?,
                duration_ms: r.get(2)?,
                watched: r.get::<_, i64>(3)? != 0,
                updated_at_ms: r.get(4)?,
                updated_by_device_id: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    /// Last-Write-Wins (LWW) upsert: incoming record wins if its `updated_at_ms` is strictly
    /// newer, or equal with a lexicographically higher `updated_by_device_id`.
    pub fn upsert_progress_lww(&self, incoming: &WatchProgress) -> rusqlite::Result<bool> {
        let existing = self.get_progress(&incoming.canonical_key)?;
        let should_apply = match existing {
            None => true,
            Some(ref cur) => lww_wins(incoming, cur),
        };
        if !should_apply {
            return Ok(false);
        }
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO watch_progress (canonical_key, position_ms, duration_ms, watched, updated_at_ms, updated_by_device_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(canonical_key) DO UPDATE SET
                position_ms=excluded.position_ms,
                duration_ms=excluded.duration_ms,
                watched=excluded.watched,
                updated_at_ms=excluded.updated_at_ms,
                updated_by_device_id=excluded.updated_by_device_id",
            params![
                incoming.canonical_key,
                incoming.position_ms,
                incoming.duration_ms,
                if incoming.watched { 1 } else { 0 },
                incoming.updated_at_ms,
                incoming.updated_by_device_id,
            ],
        )?;
        Ok(true)
    }

    pub fn merge_progress_lww(&self, incoming: &[WatchProgress]) -> rusqlite::Result<Vec<WatchProgress>> {
        for rec in incoming {
            self.upsert_progress_lww(rec)?;
        }
        self.all_progress()
    }

    pub fn insert_transfer_job(&self, job: &TransferJob) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO transfer_jobs (
                id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                updated_at_ms, concurrency, expected_fast_hash, direction, aria2_gid
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13, ?14,
                ?15, ?16, ?17, ?18, ?19, ?20,
                ?21, ?22, ?23, ?24, ?25
             )",
            params![
                job.id,
                job.item_id,
                job.canonical_key,
                job.peer_id,
                job.peer_name,
                job.file_name,
                job.title,
                job.category.as_str(),
                job.dest_path,
                job.part_path,
                job.total_bytes as i64,
                job.chunk_size as i64,
                job.total_chunks as i64,
                job.completed_chunks as i64,
                job.downloaded_bytes as i64,
                job.speed_bps as i64,
                job.eta_seconds.map(|v| v as i64),
                job.status.as_str(),
                job.error,
                job.created_at_ms,
                job.updated_at_ms,
                job.concurrency as i64,
                job.expected_fast_hash,
                job.direction,
                job.aria2_gid,
            ],
        )?;
        Ok(())
    }

    /// Persists sender-side upload reports permanently in SQLite so they never vanish on pause/fail.
    pub fn upsert_upload_job(
        &self,
        peer_id: &str,
        peer_name: &str,
        report: &TransferProgressReport,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let row_id = format!("up-{}-{}", peer_id, report.transfer_id);
        let now = now_ms();
        let safe_done = report.transferred_bytes.min(report.total_bytes.max(report.transferred_bytes));
        conn.execute(
            "INSERT INTO transfer_jobs (
                id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                updated_at_ms, concurrency, expected_fast_hash, direction, aria2_gid
             ) VALUES (
                ?1, ?2, '', ?3, ?4, ?5, ?6, 'personal',
                '', '', ?7, 4194304, 0, 0,
                ?8, ?9, ?10, ?11, NULL, ?12,
                ?12, ?13, '', 'upload', NULL
             )
             ON CONFLICT(id) DO UPDATE SET
                peer_name=excluded.peer_name,
                total_bytes=CASE WHEN excluded.total_bytes > 0 THEN excluded.total_bytes ELSE transfer_jobs.total_bytes END,
                downloaded_bytes=excluded.downloaded_bytes,
                speed_bps=excluded.speed_bps,
                eta_seconds=excluded.eta_seconds,
                status=excluded.status,
                concurrency=excluded.concurrency,
                updated_at_ms=excluded.updated_at_ms",
            params![
                row_id,
                report.item_id,
                peer_id,
                peer_name,
                report.file_name,
                report.title,
                report.total_bytes as i64,
                safe_done as i64,
                report.speed_bps as i64,
                report.eta_seconds.map(|v| v as i64),
                report.status.as_str(),
                now,
                report.concurrency.max(1) as i64,
            ],
        )?;
        Ok(())
    }

    pub fn set_transfer_aria2_gid(&self, job_id: &str, gid: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE transfer_jobs SET aria2_gid=?1, updated_at_ms=?2 WHERE id=?3",
            params![gid, now_ms(), job_id],
        )?;
        Ok(())
    }

    pub fn update_transfer_snapshot(
        &self,
        job_id: &str,
        status: TransferStatus,
        downloaded_bytes: u64,
        total_bytes: u64,
        speed_bps: u64,
        eta_seconds: Option<u64>,
        error: Option<&str>,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE transfer_jobs
             SET status=?1,
                 downloaded_bytes=?2,
                 total_bytes=CASE WHEN ?3 > 0 THEN ?3 ELSE total_bytes END,
                 speed_bps=?4,
                 eta_seconds=?5,
                 error=?6,
                 updated_at_ms=?7
             WHERE id=?8",
            params![
                status.as_str(),
                downloaded_bytes as i64,
                total_bytes as i64,
                speed_bps as i64,
                eta_seconds.map(|v| v as i64),
                error,
                now_ms(),
                job_id,
            ],
        )?;
        Ok(())
    }

    pub fn save_transfer_manifest(
        &self,
        job_id: &str,
        job: &TransferJob,
        chunks: &[TransferChunk],
    ) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE transfer_jobs
             SET total_bytes=?1, chunk_size=?2, total_chunks=?3, expected_fast_hash=?4, updated_at_ms=?5
             WHERE id=?6",
            params![
                job.total_bytes as i64,
                job.chunk_size as i64,
                chunks.len() as i64,
                job.expected_fast_hash,
                now_ms(),
                job_id,
            ],
        )?;
        for ch in chunks {
            tx.execute(
                "INSERT OR IGNORE INTO transfer_chunks (job_id, chunk_index, offset_bytes, length_bytes, expected_blake3, done)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                params![
                    job_id,
                    ch.index as i64,
                    ch.offset as i64,
                    ch.length as i64,
                    ch.blake3,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_transfer_chunks(&self, job_id: &str) -> rusqlite::Result<Vec<(TransferChunk, bool)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT chunk_index, offset_bytes, length_bytes, expected_blake3, done
             FROM transfer_chunks WHERE job_id=?1 ORDER BY chunk_index ASC",
        )?;
        let rows = stmt.query_map(params![job_id], |r| {
            Ok((
                TransferChunk {
                    index: r.get::<_, i64>(0)? as usize,
                    offset: r.get::<_, i64>(1)? as u64,
                    length: r.get::<_, i64>(2)? as u64,
                    blake3: r.get(3)?,
                },
                r.get::<_, i64>(4)? != 0,
            ))
        })?;
        rows.collect()
    }

    pub fn mark_transfer_chunk_done(
        &self,
        job_id: &str,
        chunk_index: usize,
        completed_chunks: usize,
        downloaded_bytes: u64,
        speed_bps: u64,
        eta_seconds: Option<u64>,
    ) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE transfer_chunks SET done=1 WHERE job_id=?1 AND chunk_index=?2",
            params![job_id, chunk_index as i64],
        )?;
        tx.execute(
            "UPDATE transfer_jobs
             SET completed_chunks=?1, downloaded_bytes=?2, speed_bps=?3, eta_seconds=?4, updated_at_ms=?5
             WHERE id=?6",
            params![
                completed_chunks as i64,
                downloaded_bytes as i64,
                speed_bps as i64,
                eta_seconds.map(|v| v as i64),
                now_ms(),
                job_id,
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn mark_transfer_progress_only(
        &self,
        job_id: &str,
        completed_chunks: usize,
        downloaded_bytes: u64,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE transfer_jobs
             SET completed_chunks=?1, downloaded_bytes=?2, speed_bps=0, eta_seconds=NULL, updated_at_ms=?3
             WHERE id=?4",
            params![completed_chunks as i64, downloaded_bytes as i64, now_ms(), job_id],
        )?;
        Ok(())
    }

    pub fn update_transfer_status(
        &self,
        job_id: &str,
        status: TransferStatus,
        error: Option<&str>,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let speed_reset = matches!(
            status,
            TransferStatus::Paused | TransferStatus::Failed | TransferStatus::Cancelled
        );
        if speed_reset {
            conn.execute(
                "UPDATE transfer_jobs SET status=?1, error=?2, speed_bps=0, eta_seconds=NULL, updated_at_ms=?3 WHERE id=?4",
                params![status.as_str(), error, now_ms(), job_id],
            )?;
        } else {
            conn.execute(
                "UPDATE transfer_jobs SET status=?1, error=?2, updated_at_ms=?3 WHERE id=?4",
                params![status.as_str(), error, now_ms(), job_id],
            )?;
        }
        Ok(())
    }

    pub fn mark_transfer_completed(&self, job_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE transfer_jobs
             SET status='completed', downloaded_bytes=total_bytes, completed_chunks=total_chunks,
                 speed_bps=0, eta_seconds=0, error=NULL, updated_at_ms=?1
             WHERE id=?2",
            params![now_ms(), job_id],
        )?;
        Ok(())
    }

    pub fn recover_interrupted_transfers(&self) -> rusqlite::Result<usize> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE transfer_jobs
             SET status='paused', speed_bps=0, eta_seconds=NULL, updated_at_ms=?1
             WHERE direction='download' AND status IN ('queued', 'running', 'verifying')",
            params![now_ms()],
        )
    }

    pub fn get_transfer_job(&self, job_id: &str) -> rusqlite::Result<Option<TransferJob>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                    dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                    downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                    updated_at_ms, concurrency, expected_fast_hash, direction, aria2_gid
             FROM transfer_jobs WHERE id=?1",
            params![job_id],
            row_to_transfer_job,
        )
        .optional()
    }

    pub fn list_transfer_jobs(&self) -> rusqlite::Result<Vec<TransferJob>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                    dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                    downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                    updated_at_ms, concurrency, expected_fast_hash, direction, aria2_gid
             FROM transfer_jobs ORDER BY updated_at_ms DESC",
        )?;
        let rows = stmt.query_map([], row_to_transfer_job)?;
        rows.collect()
    }

    pub fn delete_transfer_job(&self, job_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM transfer_jobs WHERE id=?1", params![job_id])?;
        Ok(())
    }

    pub fn update_item_category(
        &self,
        item_id: &str,
        category: FolderCategory,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE items SET category = ?1 WHERE id = ?2",
            params![category.as_str(), item_id],
        )?;
        Ok(())
    }

    pub fn get_advanced_settings(&self) -> crate::models::AdvancedSettings {
        let def_dl = default_download_dir();
        let download_dir = self
            .get_meta("download_dir")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(def_dl);
        let transfer_streams = self
            .get_meta("adv_transfer_streams")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
            .min(16);
        let stream_chunk_kib = self
            .get_meta("adv_stream_chunk_kib")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(512)
            .clamp(64, 4096);
        let heartbeat_secs = self
            .get_meta("adv_heartbeat_secs")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(10)
            .clamp(5, 60);
        let mpv_hwdec = self
            .get_meta("adv_mpv_hwdec")
            .filter(|s| matches!(s.as_str(), "auto-safe" | "auto" | "no"))
            .unwrap_or_else(|| "auto-safe".into());
        let mpv_extra_args = self.get_meta("adv_mpv_extra_args").unwrap_or_default();
        let auto_play_next = self
            .get_meta("adv_auto_play_next")
            .map(|s| s != "false")
            .unwrap_or(true);
        let auto_enrich_on_scan = self
            .get_meta("adv_auto_enrich_on_scan")
            .map(|s| s != "false")
            .unwrap_or(true);

        crate::models::AdvancedSettings {
            download_dir,
            transfer_streams,
            stream_chunk_kib,
            heartbeat_secs,
            mpv_hwdec,
            mpv_extra_args,
            auto_play_next,
            auto_enrich_on_scan,
        }
    }

    pub fn save_advanced_settings(
        &self,
        adv: &crate::models::AdvancedSettings,
    ) -> rusqlite::Result<crate::models::AdvancedSettings> {
        let dl = if adv.download_dir.trim().is_empty() {
            default_download_dir()
        } else {
            adv.download_dir.trim().to_string()
        };
        let hw = match adv.mpv_hwdec.as_str() {
            "auto" | "no" | "auto-safe" => adv.mpv_hwdec.as_str(),
            _ => "auto-safe",
        };
        self.set_meta("download_dir", &dl)?;
        self.set_meta("adv_transfer_streams", &adv.transfer_streams.min(16).to_string())?;
        self.set_meta("adv_stream_chunk_kib", &adv.stream_chunk_kib.clamp(64, 4096).to_string())?;
        self.set_meta("adv_heartbeat_secs", &adv.heartbeat_secs.clamp(5, 60).to_string())?;
        self.set_meta("adv_mpv_hwdec", hw)?;
        self.set_meta("adv_mpv_extra_args", adv.mpv_extra_args.trim())?;
        self.set_meta("adv_auto_play_next", if adv.auto_play_next { "true" } else { "false" })?;
        self.set_meta(
            "adv_auto_enrich_on_scan",
            if adv.auto_enrich_on_scan { "true" } else { "false" },
        )?;
        Ok(self.get_advanced_settings())
    }

    pub fn reset_advanced_settings(&self) -> rusqlite::Result<crate::models::AdvancedSettings> {
        let defaults = crate::models::AdvancedSettings {
            download_dir: default_download_dir(),
            transfer_streams: 0,
            stream_chunk_kib: 512,
            heartbeat_secs: 10,
            mpv_hwdec: "auto-safe".into(),
            mpv_extra_args: String::new(),
            auto_play_next: true,
            auto_enrich_on_scan: true,
        };
        self.save_advanced_settings(&defaults)
    }

    pub fn upsert_media_metadata(&self, m: &MediaMetadata) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let genres_json = serde_json::to_string(&m.genres).unwrap_or_else(|_| "[]".into());
        conn.execute(
            "INSERT INTO media_metadata (
                item_id, display_title, tmdb_id, anilist_id, year, season, episode, rating,
                overview, genres_json, poster_file, backdrop_file, thumb_file,
                poster_url, backdrop_url, thumb_url, match_source, locked, updated_at_ms
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17, ?18, ?19
             )
             ON CONFLICT(item_id) DO UPDATE SET
                display_title=excluded.display_title,
                tmdb_id=excluded.tmdb_id,
                anilist_id=excluded.anilist_id,
                year=excluded.year,
                season=excluded.season,
                episode=excluded.episode,
                rating=excluded.rating,
                overview=excluded.overview,
                genres_json=excluded.genres_json,
                poster_file=COALESCE(excluded.poster_file, media_metadata.poster_file),
                backdrop_file=COALESCE(excluded.backdrop_file, media_metadata.backdrop_file),
                thumb_file=COALESCE(excluded.thumb_file, media_metadata.thumb_file),
                poster_url=excluded.poster_url,
                backdrop_url=excluded.backdrop_url,
                thumb_url=excluded.thumb_url,
                match_source=excluded.match_source,
                locked=excluded.locked,
                updated_at_ms=excluded.updated_at_ms",
            params![
                m.item_id,
                m.display_title,
                m.tmdb_id,
                m.anilist_id,
                m.year,
                m.season,
                m.episode,
                m.rating,
                m.overview,
                genres_json,
                m.poster_file,
                m.backdrop_file,
                m.thumb_file,
                m.poster_url,
                m.backdrop_url,
                m.thumb_url,
                m.match_source,
                if m.locked { 1 } else { 0 },
                m.updated_at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn get_media_metadata(&self, item_id: &str) -> rusqlite::Result<Option<MediaMetadata>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT item_id, display_title, tmdb_id, anilist_id, year, season, episode, rating,
                    overview, genres_json, poster_file, backdrop_file, thumb_file,
                    poster_url, backdrop_url, thumb_url, match_source, locked, updated_at_ms
             FROM media_metadata WHERE item_id=?1",
            params![item_id],
            |r| {
                let genres_json: String = r.get(9)?;
                Ok(MediaMetadata {
                    item_id: r.get(0)?,
                    display_title: r.get(1)?,
                    tmdb_id: r.get(2)?,
                    anilist_id: r.get(3)?,
                    year: r.get(4)?,
                    season: r.get(5)?,
                    episode: r.get(6)?,
                    rating: r.get(7)?,
                    overview: r.get(8)?,
                    genres: serde_json::from_str(&genres_json).unwrap_or_default(),
                    poster_file: r.get(10)?,
                    backdrop_file: r.get(11)?,
                    thumb_file: r.get(12)?,
                    poster_url: r.get(13)?,
                    backdrop_url: r.get(14)?,
                    thumb_url: r.get(15)?,
                    match_source: r.get(16)?,
                    locked: r.get::<_, i64>(17)? != 0,
                    updated_at_ms: r.get(18)?,
                })
            },
        )
        .optional()
    }

    pub fn clear_media_metadata(&self, item_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM media_metadata WHERE item_id=?1", params![item_id])?;
        Ok(())
    }

    /// Returns all catalog items (local AND remote) with optional local folder root or remote peer info.
    pub fn list_all_items_for_enrich(
        &self,
        local_device_id: &str,
    ) -> rusqlite::Result<Vec<(MediaItem, Option<String>, Option<String>)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                    i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms,
                    i.owner_device_id, f.path, p.addresses_json, p.auth_token, p.online, p.last_seen_ms
             FROM items i
             LEFT JOIN folders f ON f.id = i.folder_id AND i.owner_device_id = ?1
             LEFT JOIN peers p ON p.id = i.owner_device_id
             WHERE i.deleted = 0
             ORDER BY i.title COLLATE NOCASE ASC",
        )?;
        let now = now_ms();
        let rows = stmt.query_map(params![local_device_id], |r| {
            let cat: String = r.get(5)?;
            let owner_id: String = r.get(11)?;
            let is_local = owner_id == local_device_id;
            let folder_root: Option<String> = r.get(12)?;
            let remote_stream_url = if !is_local {
                let addrs_json: Option<String> = r.get(13)?;
                let token: Option<String> = r.get(14)?;
                let online: Option<i64> = r.get(15)?;
                let last_seen: Option<i64> = r.get(16)?;
                if online.unwrap_or(0) != 0 && is_peer_fresh(last_seen.unwrap_or(0), now) {
                    let addrs: Vec<String> = addrs_json
                        .as_deref()
                        .and_then(|j| serde_json::from_str(j).ok())
                        .unwrap_or_default();
                    let item_id: String = r.get(0)?;
                    resolve_peer_artwork_url(
                        Some(format!("/api/v1/stream/{item_id}")),
                        addrs.first().map(String::as_str),
                        token.as_deref(),
                    )
                } else {
                    None
                }
            } else {
                None
            };
            Ok((
                MediaItem {
                    id: r.get(0)?,
                    canonical_key: r.get(1)?,
                    folder_id: r.get(2)?,
                    relative_path: r.get(3)?,
                    title: r.get(4)?,
                    category: FolderCategory::from_str_lossy(&cat),
                    size_bytes: r.get(6)?,
                    mtime_ms: r.get(7)?,
                    fast_hash: r.get(8)?,
                    container: r.get(9)?,
                    updated_at_ms: r.get(10)?,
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
                },
                folder_root,
                remote_stream_url,
            ))
        })?;
        rows.collect()
    }

    /// Exports enriched metadata keyed by canonical_key so paired devices reuse cached posters
    /// instead of hitting TMDB/AniList again.
    pub fn list_shared_metadata(&self) -> rusqlite::Result<Vec<serde_json::Value>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT i.id, i.canonical_key, m.display_title, m.tmdb_id, m.anilist_id,
                    m.year, m.season, m.episode, m.rating, m.overview, m.genres_json,
                    m.poster_file, m.backdrop_file, m.thumb_file,
                    m.poster_url, m.backdrop_url, m.thumb_url, m.match_source, m.locked
             FROM media_metadata m
             INNER JOIN items i ON i.id = m.item_id
             WHERE i.deleted = 0
               AND (m.poster_file IS NOT NULL OR m.thumb_file IS NOT NULL OR m.poster_url IS NOT NULL OR m.tmdb_id IS NOT NULL OR m.anilist_id IS NOT NULL)",
        )?;
        let rows = stmt.query_map([], |r| {
            let item_id: String = r.get(0)?;
            let poster_file: Option<String> = r.get(11)?;
            let backdrop_file: Option<String> = r.get(12)?;
            let thumb_file: Option<String> = r.get(13)?;
            let genres_json: String = r.get(10)?;
            let genres: Vec<String> = serde_json::from_str(&genres_json).unwrap_or_default();
            Ok(serde_json::json!({
                "itemId": item_id,
                "canonicalKey": r.get::<_, String>(1)?,
                "title": r.get::<_, Option<String>>(2)?,
                "tmdbId": r.get::<_, Option<i64>>(3)?,
                "anilistId": r.get::<_, Option<i64>>(4)?,
                "year": r.get::<_, Option<i32>>(5)?,
                "season": r.get::<_, Option<i32>>(6)?,
                "episode": r.get::<_, Option<i32>>(7)?,
                "rating": r.get::<_, Option<f64>>(8)?,
                "overview": r.get::<_, Option<String>>(9)?,
                "genres": genres,
                "posterUrl": poster_file.map(|_| format!("/api/v1/artwork/{item_id}?kind=poster")).or(r.get::<_, Option<String>>(14)?),
                "backdropUrl": backdrop_file.map(|_| format!("/api/v1/artwork/{item_id}?kind=backdrop")).or(r.get::<_, Option<String>>(15)?),
                "thumbnailUrl": thumb_file.map(|_| format!("/api/v1/artwork/{item_id}?kind=thumb")).or(r.get::<_, Option<String>>(16)?),
                "matchSource": r.get::<_, String>(17)?,
                "metadataLocked": r.get::<_, i64>(18)? != 0,
            }))
        })?;
        rows.collect()
    }

    /// Applies shared metadata entries received from a paired peer by matching `canonical_key`.
    /// Never overwrites manually locked items on this device.
    pub fn apply_shared_metadata_from_peer(&self, entries: &[serde_json::Value]) -> rusqlite::Result<usize> {
        let mut applied = 0usize;
        for e in entries {
            let Some(ckey) = e.get("canonicalKey").and_then(|v| v.as_str()) else {
                continue;
            };
            let matching_ids: Vec<String> = {
                let conn = self.conn.lock().unwrap();
                let mut stmt = conn.prepare("SELECT id FROM items WHERE canonical_key=?1 AND deleted=0")?;
                let rows = stmt.query_map(params![ckey], |r| r.get(0))?;
                rows.filter_map(Result::ok).collect()
            };
            for item_id in matching_ids {
                if let Ok(Some(ex)) = self.get_media_metadata(&item_id) {
                    if ex.locked || ex.poster_file.is_some() || ex.thumb_file.is_some() {
                        continue;
                    }
                }
                let genres: Vec<String> = e
                    .get("genres")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|g| g.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                let meta = MediaMetadata {
                    item_id,
                    display_title: e.get("title").and_then(|v| v.as_str()).map(str::to_string),
                    tmdb_id: e.get("tmdbId").and_then(|v| v.as_i64()),
                    anilist_id: e.get("anilistId").and_then(|v| v.as_i64()),
                    year: e.get("year").and_then(|v| v.as_i64()).map(|v| v as i32),
                    season: e.get("season").and_then(|v| v.as_i64()).map(|v| v as i32),
                    episode: e.get("episode").and_then(|v| v.as_i64()).map(|v| v as i32),
                    rating: e.get("rating").and_then(|v| v.as_f64()),
                    overview: e.get("overview").and_then(|v| v.as_str()).map(str::to_string),
                    genres,
                    poster_file: None,
                    backdrop_file: None,
                    thumb_file: None,
                    poster_url: e.get("posterUrl").and_then(|v| v.as_str()).map(str::to_string),
                    backdrop_url: e.get("backdropUrl").and_then(|v| v.as_str()).map(str::to_string),
                    thumb_url: e.get("thumbnailUrl").and_then(|v| v.as_str()).map(str::to_string),
                    match_source: e
                        .get("matchSource")
                        .and_then(|v| v.as_str())
                        .unwrap_or("peer")
                        .to_string(),
                    locked: false,
                    updated_at_ms: now_ms(),
                };
                if self.upsert_media_metadata(&meta).is_ok() {
                    applied += 1;
                }
            }
        }
        Ok(applied)
    }

    pub fn list_local_items_for_enrich(&self, local_device_id: &str) -> rusqlite::Result<Vec<(MediaItem, String)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                    i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms, f.path
             FROM items i
             INNER JOIN folders f ON f.id = i.folder_id
             WHERE i.owner_device_id=?1 AND i.deleted=0
             ORDER BY i.title COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map(params![local_device_id], |r| {
            let cat: String = r.get(5)?;
            Ok((
                MediaItem {
                    id: r.get(0)?,
                    canonical_key: r.get(1)?,
                    folder_id: r.get(2)?,
                    relative_path: r.get(3)?,
                    title: r.get(4)?,
                    category: FolderCategory::from_str_lossy(&cat),
                    size_bytes: r.get(6)?,
                    mtime_ms: r.get(7)?,
                    fast_hash: r.get(8)?,
                    container: r.get(9)?,
                    updated_at_ms: r.get(10)?,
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
                },
                r.get::<_, String>(11)?,
            ))
        })?;
        rows.collect()
    }

    pub fn upsert_remote_metadata_from_items(&self, items: &[MediaItem]) -> rusqlite::Result<()> {
        for item in items {
            let has_any = item.tmdb_id.is_some()
                || item.anilist_id.is_some()
                || item.year.is_some()
                || item.rating.is_some()
                || item.overview.is_some()
                || !item.genres.is_empty()
                || item.poster_url.is_some()
                || item.backdrop_url.is_some()
                || item.thumbnail_url.is_some();
            if !has_any {
                continue;
            }
            if let Ok(Some(existing)) = self.get_media_metadata(&item.id) {
                if existing.locked {
                    continue;
                }
            }
            let meta = MediaMetadata {
                item_id: item.id.clone(),
                display_title: Some(item.title.clone()),
                tmdb_id: item.tmdb_id,
                anilist_id: item.anilist_id,
                year: item.year,
                season: item.season,
                episode: item.episode,
                rating: item.rating,
                overview: item.overview.clone(),
                genres: item.genres.clone(),
                poster_file: None,
                backdrop_file: None,
                thumb_file: None,
                poster_url: item.poster_url.clone(),
                backdrop_url: item.backdrop_url.clone(),
                thumb_url: item.thumbnail_url.clone(),
                match_source: item.match_source.clone().unwrap_or_else(|| "peer".into()),
                locked: item.metadata_locked,
                updated_at_ms: item.updated_at_ms,
            };
            self.upsert_media_metadata(&meta)?;
        }
        Ok(())
    }

    pub fn resolve_artwork_file(&self, item_id: &str, kind: &str) -> rusqlite::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let col = match kind {
            "backdrop" => "backdrop_file",
            "thumb" | "thumbnail" => "thumb_file",
            _ => "poster_file",
        };
        let sql = format!("SELECT {col} FROM media_metadata WHERE item_id=?1");
        conn.query_row(&sql, params![item_id], |r| r.get::<_, Option<String>>(0))
            .optional()
            .map(|o| o.flatten())
    }

    #[allow(dead_code)]
    pub fn default_port() -> u16 {
        DEFAULT_PORT
    }
}

pub fn resolve_peer_artwork_url(
    raw_url: Option<String>,
    peer_addr: Option<&str>,
    peer_token: Option<&str>,
) -> Option<String> {
    let url = raw_url?.trim().to_string();
    if url.is_empty() {
        return None;
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        return Some(url);
    }
    let addr = peer_addr?.trim().trim_end_matches('/');
    let base = if addr.starts_with("http://") || addr.starts_with("https://") {
        addr.to_string()
    } else if addr.contains(':') {
        format!("http://{addr}")
    } else {
        format!("http://{addr}:{DEFAULT_PORT}")
    };
    let path = if url.starts_with('/') { url } else { format!("/{url}") };
    let sep = if path.contains('?') { '&' } else { '?' };
    match peer_token.filter(|t| !t.is_empty()) {
        Some(tok) => Some(format!("{base}{path}{sep}token={tok}")),
        None => Some(format!("{base}{path}")),
    }
}

pub fn lww_wins(incoming: &WatchProgress, current: &WatchProgress) -> bool {
    if incoming.updated_at_ms != current.updated_at_ms {
        incoming.updated_at_ms > current.updated_at_ms
    } else {
        incoming.updated_by_device_id > current.updated_by_device_id
    }
}

fn row_to_transfer_job(r: &rusqlite::Row<'_>) -> rusqlite::Result<TransferJob> {
    let cat: String = r.get(7)?;
    let status: String = r.get(17)?;
    let eta: Option<i64> = r.get(16)?;
    let direction: String = r.get(23).unwrap_or_else(|_| "download".into());
    let aria2_gid: Option<String> = r.get(24).unwrap_or(None);
    Ok(TransferJob {
        id: r.get(0)?,
        item_id: r.get(1)?,
        canonical_key: r.get(2)?,
        peer_id: r.get(3)?,
        peer_name: r.get(4)?,
        file_name: r.get(5)?,
        title: r.get(6)?,
        category: FolderCategory::from_str_lossy(&cat),
        dest_path: r.get(8)?,
        part_path: r.get(9)?,
        total_bytes: r.get::<_, i64>(10)?.max(0) as u64,
        chunk_size: r.get::<_, i64>(11)?.max(1) as usize,
        total_chunks: r.get::<_, i64>(12)?.max(0) as usize,
        completed_chunks: r.get::<_, i64>(13)?.max(0) as usize,
        downloaded_bytes: r.get::<_, i64>(14)?.max(0) as u64,
        speed_bps: r.get::<_, i64>(15)?.max(0) as u64,
        eta_seconds: eta.map(|v| v.max(0) as u64),
        status: TransferStatus::from_str_lossy(&status),
        error: r.get(18)?,
        created_at_ms: r.get(19)?,
        updated_at_ms: r.get(20)?,
        concurrency: r.get::<_, i64>(21)?.max(1) as usize,
        expected_fast_hash: r.get(22)?,
        direction,
        aria2_gid,
    })
}

pub fn default_download_dir() -> String {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return std::path::PathBuf::from(home)
            .join("Downloads")
            .join("muxy")
            .to_string_lossy()
            .to_string();
    }
    "Downloads/muxy".to_string()
}

impl Database {
    pub fn insert_share_link(
        &self,
        link: &ShareLink,
        pin_hash: Option<&str>,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO share_links (
                token, item_id, owner_device_id, title, file_name, size_bytes,
                allow_download, pin_hash, provider, public_url, created_at_ms,
                expires_at_ms, revoked, view_count, last_accessed_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                link.token,
                link.item_id,
                link.owner_device_id,
                link.title,
                link.file_name,
                link.size_bytes,
                if link.allow_download { 1 } else { 0 },
                pin_hash,
                link.provider.as_str(),
                link.public_url,
                link.created_at_ms,
                link.expires_at_ms,
                if link.revoked { 1 } else { 0 },
                link.view_count,
                link.last_accessed_ms,
            ],
        )?;
        Ok(())
    }

    pub fn get_share_link(&self, token: &str) -> rusqlite::Result<Option<StoredShareLink>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT token, item_id, owner_device_id, title, file_name, size_bytes,
                    allow_download, pin_hash, provider, public_url, created_at_ms,
                    expires_at_ms, revoked, view_count, last_accessed_ms
             FROM share_links WHERE token=?1",
            params![token],
            |r| {
                let pin_hash: Option<String> = r.get(7)?;
                let provider_raw: String = r.get(8)?;
                Ok(StoredShareLink {
                    link: ShareLink {
                        token: r.get(0)?,
                        item_id: r.get(1)?,
                        owner_device_id: r.get(2)?,
                        title: r.get(3)?,
                        file_name: r.get(4)?,
                        size_bytes: r.get(5)?,
                        allow_download: r.get::<_, i64>(6)? != 0,
                        has_pin: pin_hash.is_some(),
                        provider: ShareProvider::from_str_lossy(&provider_raw),
                        public_url: r.get(9)?,
                        created_at_ms: r.get(10)?,
                        expires_at_ms: r.get(11)?,
                        revoked: r.get::<_, i64>(12)? != 0,
                        view_count: r.get(13)?,
                        last_accessed_ms: r.get(14)?,
                    },
                    pin_hash,
                })
            },
        )
        .optional()
    }

    pub fn list_share_links(&self) -> rusqlite::Result<Vec<ShareLink>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT token, item_id, owner_device_id, title, file_name, size_bytes,
                    allow_download, pin_hash, provider, public_url, created_at_ms,
                    expires_at_ms, revoked, view_count, last_accessed_ms
             FROM share_links ORDER BY created_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let pin_hash: Option<String> = r.get(7)?;
            let provider_raw: String = r.get(8)?;
            Ok(ShareLink {
                token: r.get(0)?,
                item_id: r.get(1)?,
                owner_device_id: r.get(2)?,
                title: r.get(3)?,
                file_name: r.get(4)?,
                size_bytes: r.get(5)?,
                allow_download: r.get::<_, i64>(6)? != 0,
                has_pin: pin_hash.is_some(),
                provider: ShareProvider::from_str_lossy(&provider_raw),
                public_url: r.get(9)?,
                created_at_ms: r.get(10)?,
                expires_at_ms: r.get(11)?,
                revoked: r.get::<_, i64>(12)? != 0,
                view_count: r.get(13)?,
                last_accessed_ms: r.get(14)?,
            })
        })?;
        rows.collect()
    }

    pub fn record_share_view(&self, token: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE share_links SET view_count = view_count + 1, last_accessed_ms = ?1 WHERE token = ?2",
            params![now_ms(), token],
        )?;
        Ok(())
    }

    pub fn revoke_share_link(&self, token: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE share_links SET revoked = 1 WHERE token = ?1",
            params![token],
        )?;
        Ok(())
    }

    pub fn delete_share_link(&self, token: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM share_links WHERE token = ?1", params![token])?;
        Ok(())
    }

    pub fn count_active_shares_by_provider(&self, provider: ShareProvider) -> i64 {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM share_links WHERE provider = ?1 AND revoked = 0 AND expires_at_ms > ?2",
            params![provider.as_str(), now_ms()],
            |r| r.get(0),
        )
        .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_is_single_use_and_respects_expiry() {
        let db = Database::open_in_memory().unwrap();
        db.create_pair_pin("123456", now_ms() + 60_000).unwrap();
        assert!(db.consume_pair_pin("123456").unwrap());
        assert!(!db.consume_pair_pin("123456").unwrap());

        db.create_pair_pin("999999", now_ms() - 10).unwrap();
        assert!(!db.consume_pair_pin("999999").unwrap());
    }

    #[test]
    fn offline_peer_items_remain_in_merged_catalog() {
        let db = Database::open_in_memory().unwrap();
        let local = db.get_identity(DEFAULT_PORT);
        let peer = DeviceInfo {
            id: "peer-linux".into(),
            name: "Linux Box".into(),
            platform: Platform::Linux,
            online: false,
            last_seen_ms: now_ms() - 3600_000,
            addresses: vec!["100.64.0.9:47820".into()],
            can_host: true,
            version: "0.1.0-alpha.1".into(),
        };
        db.upsert_peer(&peer, "tok-abc").unwrap();
        let item = MediaItem {
            id: "it-1".into(),
            canonical_key: "hash:abc".into(),
            folder_id: "f-remote".into(),
            relative_path: "Frieren/01.mkv".into(),
            title: "Frieren 01".into(),
            category: FolderCategory::Anime,
            size_bytes: 1000,
            mtime_ms: 100,
            fast_hash: "abc".into(),
            container: Some("mkv".into()),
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
        db.apply_scan_changes(&peer.id, &[item], &[]).unwrap();

        let catalog = db.merged_catalog(&local).unwrap();
        assert_eq!(catalog.len(), 1);
        assert!(!catalog[0].online);
        assert_eq!(catalog[0].device_name, "Linux Box");
    }

    #[test]
    fn lww_progress_resolves_conflicts_deterministically() {
        let db = Database::open_in_memory().unwrap();
        let older = WatchProgress {
            canonical_key: "hash:movie1".into(),
            position_ms: 10_000,
            duration_ms: 100_000,
            watched: false,
            updated_at_ms: 1_000,
            updated_by_device_id: "dev-a".into(),
        };
        let newer = WatchProgress {
            position_ms: 45_000,
            updated_at_ms: 2_000,
            updated_by_device_id: "dev-b".into(),
            ..older.clone()
        };
        let stale_retry = WatchProgress {
            position_ms: 5_000,
            updated_at_ms: 1_500,
            updated_by_device_id: "dev-z".into(),
            ..older.clone()
        };
        let tie_winner = WatchProgress {
            position_ms: 60_000,
            updated_at_ms: 2_000,
            updated_by_device_id: "dev-c".into(),
            ..older.clone()
        };

        assert!(db.upsert_progress_lww(&older).unwrap());
        assert!(db.upsert_progress_lww(&newer).unwrap());
        assert!(!db.upsert_progress_lww(&stale_retry).unwrap());
        assert_eq!(db.get_progress("hash:movie1").unwrap().unwrap().position_ms, 45_000);

        assert!(db.upsert_progress_lww(&tie_winner).unwrap());
        assert_eq!(db.get_progress("hash:movie1").unwrap().unwrap().position_ms, 60_000);
    }

    #[test]
    fn recent_inbound_heartbeat_prevents_false_offline_flap() {
        let db = Database::open_in_memory().unwrap();
        let peer = DeviceInfo {
            id: "peer-mobile".into(),
            name: "Mobile Peer".into(),
            platform: Platform::Android,
            online: true,
            last_seen_ms: now_ms(),
            addresses: vec!["100.64.0.2:47820".into()],
            can_host: false,
            version: "0.1.0-alpha.1".into(),
        };
        db.upsert_peer(&peer, "tok-m").unwrap();

        // Outgoing probe fails, but inbound heartbeat arrived moments ago -> stays Online
        assert!(!db.mark_peer_offline_if_stale("peer-mobile").unwrap());
        assert!(db.find_peer_by_id("peer-mobile").unwrap().unwrap().info.online);

        // Once last_seen_ms is older than TTL -> transitions cleanly to Offline
        db.set_peer_status("peer-mobile", true, Some(now_ms() - crate::models::PEER_ONLINE_TTL_MS - 1_000)).unwrap();
        assert!(db.mark_peer_offline_if_stale("peer-mobile").unwrap());
        assert!(!db.find_peer_by_id("peer-mobile").unwrap().unwrap().info.online);
    }

    #[test]
    fn media_metadata_persists_and_respects_manual_lock() {
        let db = Database::open_in_memory().unwrap();
        let local = db.get_identity(DEFAULT_PORT);
        let folder = db.add_folder("Movies", "C:/Media", FolderCategory::Movies).unwrap();
        let item = MediaItem {
            id: "m-1".into(),
            canonical_key: "hash:m1".into(),
            folder_id: folder.id,
            relative_path: "Dune.2024.mkv".into(),
            title: "Dune 2024".into(),
            category: FolderCategory::Movies,
            size_bytes: 4000,
            mtime_ms: 100,
            fast_hash: "m1".into(),
            container: Some("mkv".into()),
            updated_at_ms: now_ms(),
            year: Some(2024),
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
        db.apply_scan_changes(&local.device_id, &[item], &[]).unwrap();

        let meta = MediaMetadata {
            item_id: "m-1".into(),
            display_title: Some("Dune: Part Two".into()),
            tmdb_id: Some(693134),
            anilist_id: None,
            year: Some(2024),
            season: None,
            episode: None,
            rating: Some(8.3),
            overview: Some("Paul Atreides unites with the Fremen.".into()),
            genres: vec!["Sci-Fi".into(), "Adventure".into()],
            poster_file: Some("abc_poster.jpg".into()),
            backdrop_file: Some("abc_backdrop.jpg".into()),
            thumb_file: None,
            poster_url: None,
            backdrop_url: None,
            thumb_url: None,
            match_source: "tmdb".into(),
            locked: true,
            updated_at_ms: now_ms(),
        };
        db.upsert_media_metadata(&meta).unwrap();

        let catalog = db.merged_catalog(&local).unwrap();
        assert_eq!(catalog[0].item.title, "Dune: Part Two");
        assert_eq!(catalog[0].item.tmdb_id, Some(693134));
        assert_eq!(catalog[0].item.rating, Some(8.3));
        assert!(catalog[0].item.metadata_locked);
        assert!(catalog[0].item.poster_url.as_deref().unwrap().contains("/api/v1/artwork/m-1?kind=poster"));
        assert_eq!(db.resolve_artwork_file("m-1", "backdrop").unwrap().as_deref(), Some("abc_backdrop.jpg"));

        // Incoming remote update must not overwrite locked metadata
        let mut remote_override = catalog[0].item.clone();
        remote_override.title = "Wrong Match".into();
        remote_override.tmdb_id = Some(999);
        remote_override.metadata_locked = false;
        db.upsert_remote_metadata_from_items(&[remote_override]).unwrap();
        assert_eq!(db.get_media_metadata("m-1").unwrap().unwrap().tmdb_id, Some(693134));
    }

    #[test]
    fn share_links_support_watch_only_pin_expiry_and_revoke() {
        let db = Database::open_in_memory().unwrap();
        let now = now_ms();
        let link = ShareLink {
            token: "tok-share-1".into(),
            item_id: "item-1".into(),
            owner_device_id: "dev-1".into(),
            title: "Sample Film".into(),
            file_name: "sample.mp4".into(),
            size_bytes: 123_456,
            allow_download: false,
            has_pin: true,
            provider: ShareProvider::TailscaleFunnel,
            public_url: Some("https://example.ts.net/s/tok-share-1".into()),
            created_at_ms: now,
            expires_at_ms: now + 3_600_000,
            revoked: false,
            view_count: 0,
            last_accessed_ms: None,
        };
        db.insert_share_link(&link, Some("pinhash-abc")).unwrap();

        let stored = db.get_share_link("tok-share-1").unwrap().unwrap();
        assert!(!stored.link.allow_download);
        assert!(stored.link.has_pin);
        assert_eq!(stored.pin_hash.as_deref(), Some("pinhash-abc"));
        assert_eq!(db.count_active_shares_by_provider(ShareProvider::TailscaleFunnel), 1);

        db.record_share_view("tok-share-1").unwrap();
        assert_eq!(db.get_share_link("tok-share-1").unwrap().unwrap().link.view_count, 1);

        db.revoke_share_link("tok-share-1").unwrap();
        assert!(db.get_share_link("tok-share-1").unwrap().unwrap().link.revoked);
        assert_eq!(db.count_active_shares_by_provider(ShareProvider::TailscaleFunnel), 0);

        db.delete_share_link("tok-share-1").unwrap();
        assert!(db.get_share_link("tok-share-1").unwrap().is_none());
    }
}
