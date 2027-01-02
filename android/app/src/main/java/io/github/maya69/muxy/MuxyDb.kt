package io.github.maya69.muxy

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import android.os.Build
import org.json.JSONArray
import java.util.UUID

class MuxyDb(context: Context) : SQLiteOpenHelper(context.applicationContext, "muxy.sqlite", null, 5) {

    companion object {
        @Volatile
        private var instance: MuxyDb? = null

        fun getInstance(context: Context): MuxyDb =
            instance ?: synchronized(this) {
                instance ?: MuxyDb(context.applicationContext).also { instance = it }
            }
    }

    override fun onConfigure(db: SQLiteDatabase) {
        super.onConfigure(db)
        db.enableWriteAheadLogging()
    }

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS folders (
                id TEXT PRIMARY KEY,
                label TEXT NOT NULL,
                path TEXT NOT NULL UNIQUE,
                category TEXT NOT NULL,
                created_at_ms INTEGER NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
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
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS peers (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                platform TEXT NOT NULL,
                addresses_json TEXT NOT NULL,
                auth_token TEXT NOT NULL,
                online INTEGER NOT NULL DEFAULT 0,
                last_seen_ms INTEGER NOT NULL,
                catalog_cursor_ms INTEGER NOT NULL DEFAULT 0,
                version TEXT NOT NULL
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS pair_sessions (
                pin TEXT PRIMARY KEY,
                expires_at_ms INTEGER NOT NULL,
                used INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS watch_progress (
                canonical_key TEXT PRIMARY KEY,
                position_ms INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                watched INTEGER NOT NULL DEFAULT 0,
                updated_at_ms INTEGER NOT NULL,
                updated_by_device_id TEXT NOT NULL
            )
            """.trimIndent()
        )
        createTransferTables(db)
        createMetadataTable(db)

        val devId = "mx-${UUID.randomUUID().toString().replace("-", "")}"
        val devName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifEmpty { "Android Device" }
        db.insert("meta", null, ContentValues().apply {
            put("key", "device_id")
            put("value", devId)
        })
        db.insert("meta", null, ContentValues().apply {
            put("key", "device_name")
            put("value", devName)
        })
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        if (oldVersion < 2) {
            createWatchProgressTable(db)
        }
        if (oldVersion < 3) {
            createTransferTables(db)
        }
        if (oldVersion < 4) {
            ensureDirectionColumn(db)
        }
        if (oldVersion < 5) {
            createMetadataTable(db)
        }
    }

    override fun onOpen(db: SQLiteDatabase) {
        super.onOpen(db)
        if (!db.isReadOnly) {
            createWatchProgressTable(db)
            createTransferTables(db)
            ensureDirectionColumn(db)
            createMetadataTable(db)
        }
    }

    private fun createMetadataTable(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS media_metadata (
                item_id TEXT PRIMARY KEY,
                year INTEGER,
                season INTEGER,
                episode INTEGER,
                tmdb_id INTEGER,
                anilist_id INTEGER,
                rating REAL,
                overview TEXT,
                genres_json TEXT NOT NULL DEFAULT '[]',
                poster_url TEXT,
                backdrop_url TEXT,
                thumb_url TEXT,
                match_source TEXT
            )
            """.trimIndent()
        )
    }

    private fun ensureDirectionColumn(db: SQLiteDatabase) {
        try {
            db.execSQL("ALTER TABLE transfer_jobs ADD COLUMN direction TEXT NOT NULL DEFAULT 'download'")
        } catch (_: Exception) {
        }
    }

    private fun createTransferTables(db: SQLiteDatabase) {
        db.execSQL(
            """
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
                direction TEXT NOT NULL DEFAULT 'download'
            )
            """.trimIndent()
        )
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS transfer_chunks (
                job_id TEXT NOT NULL,
                chunk_index INTEGER NOT NULL,
                offset_bytes INTEGER NOT NULL,
                length_bytes INTEGER NOT NULL,
                expected_blake3 TEXT,
                done INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (job_id, chunk_index)
            )
            """.trimIndent()
        )
    }

    private fun createWatchProgressTable(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS watch_progress (
                canonical_key TEXT PRIMARY KEY,
                position_ms INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                watched INTEGER NOT NULL DEFAULT 0,
                updated_at_ms INTEGER NOT NULL,
                updated_by_device_id TEXT NOT NULL
            )
            """.trimIndent()
        )
        createTransferTables(db)
    }

    fun deviceId(): String = getMeta("device_id") ?: "mx-android"
    fun deviceName(): String = getMeta("device_name") ?: "Android Device"

    fun getMeta(key: String): String? {
        readableDatabase.rawQuery("SELECT value FROM meta WHERE key=?", arrayOf(key)).use { c ->
            return if (c.moveToFirst()) c.getString(0) else null
        }
    }

    fun setMeta(key: String, value: String) {
        writableDatabase.execSQL(
            "INSERT INTO meta (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            arrayOf<Any>(key, value)
        )
    }

    fun upsertItemMetadata(
        itemId: String,
        year: Int?,
        season: Int?,
        episode: Int?,
        tmdbId: Long?,
        anilistId: Long?,
        rating: Double?,
        overview: String?,
        genres: List<String>,
        posterUrl: String?,
        backdropUrl: String?,
        thumbUrl: String?,
        matchSource: String?
    ) {
        writableDatabase.execSQL(
            """
            INSERT INTO media_metadata (
                item_id, year, season, episode, tmdb_id, anilist_id, rating,
                overview, genres_json, poster_url, backdrop_url, thumb_url, match_source
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(item_id) DO UPDATE SET
                year=COALESCE(excluded.year, media_metadata.year),
                season=COALESCE(excluded.season, media_metadata.season),
                episode=COALESCE(excluded.episode, media_metadata.episode),
                tmdb_id=COALESCE(excluded.tmdb_id, media_metadata.tmdb_id),
                anilist_id=COALESCE(excluded.anilist_id, media_metadata.anilist_id),
                rating=COALESCE(excluded.rating, media_metadata.rating),
                overview=COALESCE(excluded.overview, media_metadata.overview),
                genres_json=CASE WHEN excluded.genres_json != '[]' THEN excluded.genres_json ELSE media_metadata.genres_json END,
                poster_url=COALESCE(excluded.poster_url, media_metadata.poster_url),
                backdrop_url=COALESCE(excluded.backdrop_url, media_metadata.backdrop_url),
                thumb_url=COALESCE(excluded.thumb_url, media_metadata.thumb_url),
                match_source=COALESCE(excluded.match_source, media_metadata.match_source)
            """.trimIndent(),
            arrayOf<Any?>(
                itemId, year, season, episode, tmdbId, anilistId, rating,
                overview, JSONArray(genres).toString(), posterUrl, backdropUrl, thumbUrl, matchSource
            )
        )
    }

    fun applySharedMetadata(entries: JSONArray, peerAddresses: List<String>, authToken: String): Int {
        var applied = 0
        for (i in 0 until entries.length()) {
            val o = entries.optJSONObject(i) ?: continue
            val ckey = o.optString("canonicalKey", "").ifBlank { continue }
            val ids = mutableListOf<String>()
            readableDatabase.rawQuery(
                "SELECT id FROM items WHERE canonical_key=? AND deleted=0",
                arrayOf(ckey)
            ).use { c ->
                while (c.moveToNext()) ids.add(c.getString(0))
            }
            if (ids.isEmpty()) continue
            val genresArr = o.optJSONArray("genres")
            val genres = if (genresArr != null) (0 until genresArr.length()).map { genresArr.getString(it) } else emptyList()
            fun optStr(k: String): String? = if (o.has(k) && !o.isNull(k)) o.optString(k).takeIf { it.isNotBlank() } else null
            val poster = MuxyMetadataHelpers.resolveArtworkUrl(optStr("posterUrl"), peerAddresses, authToken)
            val backdrop = MuxyMetadataHelpers.resolveArtworkUrl(optStr("backdropUrl"), peerAddresses, authToken)
            val thumb = MuxyMetadataHelpers.resolveArtworkUrl(optStr("thumbnailUrl"), peerAddresses, authToken)
            for (id in ids) {
                upsertItemMetadata(
                    itemId = id,
                    year = if (o.has("year") && !o.isNull("year")) o.optInt("year") else null,
                    season = if (o.has("season") && !o.isNull("season")) o.optInt("season") else null,
                    episode = if (o.has("episode") && !o.isNull("episode")) o.optInt("episode") else null,
                    tmdbId = if (o.has("tmdbId") && !o.isNull("tmdbId")) o.optLong("tmdbId") else null,
                    anilistId = if (o.has("anilistId") && !o.isNull("anilistId")) o.optLong("anilistId") else null,
                    rating = if (o.has("rating") && !o.isNull("rating")) o.optDouble("rating") else null,
                    overview = optStr("overview"),
                    genres = genres,
                    posterUrl = poster,
                    backdropUrl = backdrop,
                    thumbUrl = thumb,
                    matchSource = optStr("matchSource")
                )
                applied++
            }
        }
        return applied
    }

    fun addFolder(label: String, uriPath: String, category: FolderCategory): SharedFolder {
        val id = "fld-${UUID.randomUUID().toString().replace("-", "").take(12)}"
        val safeLabel = label.trim().ifEmpty { "Shared Folder" }
        writableDatabase.execSQL(
            """
            INSERT INTO folders (id, label, path, category, created_at_ms)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(path) DO UPDATE SET label=excluded.label, category=excluded.category
            """.trimIndent(),
            arrayOf<Any>(id, safeLabel, uriPath, category.wire, System.currentTimeMillis())
        )
        return listFolders().first { it.path == uriPath }
    }

    fun removeFolder(folderId: String) {
        val ts = System.currentTimeMillis()
        writableDatabase.execSQL("UPDATE items SET deleted=1, updated_at_ms=? WHERE folder_id=?", arrayOf<Any>(ts, folderId))
        writableDatabase.execSQL("DELETE FROM folders WHERE id=?", arrayOf<Any>(folderId))
    }

    fun listFolders(): List<SharedFolder> {
        val out = mutableListOf<SharedFolder>()
        readableDatabase.rawQuery(
            """
            SELECT f.id, f.label, f.path, f.category,
                   (SELECT COUNT(*) FROM items i WHERE i.folder_id=f.id AND i.deleted=0)
            FROM folders f ORDER BY f.created_at_ms ASC
            """.trimIndent(),
            null
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    SharedFolder(
                        id = c.getString(0),
                        label = c.getString(1),
                        path = c.getString(2),
                        category = FolderCategory.fromWire(c.getString(3)),
                        itemCount = c.getInt(4)
                    )
                )
            }
        }
        return out
    }

    fun upsertItems(ownerDeviceId: String, items: List<MediaItem>, deletedIds: List<String> = emptyList()) {
        val db = writableDatabase
        db.beginTransaction()
        try {
            for (item in items) {
                db.execSQL(
                    """
                    INSERT INTO items (
                        id, owner_device_id, canonical_key, folder_id, relative_path, title,
                        category, size_bytes, mtime_ms, fast_hash, container, updated_at_ms, deleted
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)
                    ON CONFLICT(id) DO UPDATE SET
                        canonical_key=excluded.canonical_key,
                        title=excluded.title,
                        category=excluded.category,
                        size_bytes=excluded.size_bytes,
                        mtime_ms=excluded.mtime_ms,
                        fast_hash=excluded.fast_hash,
                        container=excluded.container,
                        updated_at_ms=excluded.updated_at_ms,
                        deleted=0
                    """.trimIndent(),
                    arrayOf<Any?>(
                        item.id,
                        ownerDeviceId,
                        item.canonicalKey,
                        item.folderId,
                        item.relativePath,
                        item.title,
                        item.category.wire,
                        item.sizeBytes,
                        item.mtimeMs,
                        item.fastHash,
                        item.container,
                        item.updatedAtMs
                    )
                )
                val hasMeta = item.year != null || item.season != null || item.episode != null ||
                    item.tmdbId != null || item.anilistId != null || item.rating != null ||
                    !item.overview.isNullOrBlank() || item.genres.isNotEmpty() ||
                    !item.posterUrl.isNullOrBlank() || !item.backdropUrl.isNullOrBlank() ||
                    !item.thumbnailUrl.isNullOrBlank()
                if (hasMeta) {
                    db.execSQL(
                        """
                        INSERT INTO media_metadata (
                            item_id, year, season, episode, tmdb_id, anilist_id, rating,
                            overview, genres_json, poster_url, backdrop_url, thumb_url, match_source
                        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                        ON CONFLICT(item_id) DO UPDATE SET
                            year=excluded.year,
                            season=excluded.season,
                            episode=excluded.episode,
                            tmdb_id=excluded.tmdb_id,
                            anilist_id=excluded.anilist_id,
                            rating=excluded.rating,
                            overview=excluded.overview,
                            genres_json=excluded.genres_json,
                            poster_url=excluded.poster_url,
                            backdrop_url=excluded.backdrop_url,
                            thumb_url=excluded.thumb_url,
                            match_source=excluded.match_source
                        """.trimIndent(),
                        arrayOf<Any?>(
                            item.id,
                            item.year,
                            item.season,
                            item.episode,
                            item.tmdbId,
                            item.anilistId,
                            item.rating,
                            item.overview,
                            JSONArray(item.genres).toString(),
                            item.posterUrl,
                            item.backdropUrl,
                            item.thumbnailUrl,
                            item.matchSource
                        )
                    )
                }
            }
            val ts = System.currentTimeMillis()
            for (id in deletedIds) {
                db.execSQL(
                    "UPDATE items SET deleted=1, updated_at_ms=? WHERE id=? AND owner_device_id=?",
                    arrayOf<Any>(ts, id, ownerDeviceId)
                )
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun localCatalogDelta(sinceMs: Long): Pair<List<MediaItem>, List<String>> {
        val items = mutableListOf<MediaItem>()
        val deleted = mutableListOf<String>()
        readableDatabase.rawQuery(
            """
            SELECT id, canonical_key, folder_id, relative_path, title, category,
                   size_bytes, mtime_ms, fast_hash, container, updated_at_ms, deleted
            FROM items WHERE owner_device_id=? AND updated_at_ms>? ORDER BY updated_at_ms ASC
            """.trimIndent(),
            arrayOf(deviceId(), sinceMs.toString())
        ).use { c ->
            while (c.moveToNext()) {
                val item = MediaItem(
                    id = c.getString(0),
                    canonicalKey = c.getString(1),
                    folderId = c.getString(2),
                    relativePath = c.getString(3),
                    title = c.getString(4),
                    category = FolderCategory.fromWire(c.getString(5)),
                    sizeBytes = c.getLong(6),
                    mtimeMs = c.getLong(7),
                    fastHash = c.getString(8),
                    container = if (c.isNull(9)) null else c.getString(9),
                    updatedAtMs = c.getLong(10)
                )
                if (c.getInt(11) != 0) deleted.add(item.id) else items.add(item)
            }
        }
        return items to deleted
    }

    fun localCatalogUpdatedAt(): Long {
        readableDatabase.rawQuery(
            "SELECT COALESCE(MAX(updated_at_ms), 0) FROM items WHERE owner_device_id=?",
            arrayOf(deviceId())
        ).use { c ->
            return if (c.moveToFirst()) c.getLong(0) else 0L
        }
    }

    fun mergedCatalog(): List<CatalogEntry> {
        val localId = deviceId()
        val localName = deviceName()
        val out = mutableListOf<CatalogEntry>()
        readableDatabase.rawQuery(
            """
            SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                   i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms,
                   i.owner_device_id, p.name, p.platform, p.online, p.last_seen_ms,
                   w.position_ms, w.duration_ms, w.watched, w.updated_at_ms, w.updated_by_device_id,
                   m.year, m.season, m.episode, m.tmdb_id, m.anilist_id, m.rating,
                   m.overview, m.genres_json, m.poster_url, m.backdrop_url, m.thumb_url, m.match_source
            FROM items i
            LEFT JOIN peers p ON p.id = i.owner_device_id
            LEFT JOIN watch_progress w ON w.canonical_key = i.canonical_key
            LEFT JOIN media_metadata m ON m.item_id = i.id
            WHERE i.deleted = 0
            ORDER BY i.title COLLATE NOCASE ASC
            """.trimIndent(),
            null
        ).use { c ->
            while (c.moveToNext()) {
                val ownerId = c.getString(11)
                val isLocal = ownerId == localId
                val canonicalKey = c.getString(1)
                val progress = if (c.isNull(16)) null else WatchProgress(
                    canonicalKey = canonicalKey,
                    positionMs = c.getLong(16),
                    durationMs = c.getLong(17),
                    watched = c.getInt(18) != 0,
                    updatedAtMs = c.getLong(19),
                    updatedByDeviceId = c.getString(20)
                )
                val genres = if (c.isNull(28)) emptyList() else runCatching {
                    val arr = JSONArray(c.getString(28))
                    (0 until arr.length()).map { arr.getString(it) }
                }.getOrDefault(emptyList())
                out.add(
                    CatalogEntry(
                        item = MediaItem(
                            id = c.getString(0),
                            canonicalKey = canonicalKey,
                            folderId = c.getString(2),
                            relativePath = c.getString(3),
                            title = c.getString(4),
                            category = FolderCategory.fromWire(c.getString(5)),
                            sizeBytes = c.getLong(6),
                            mtimeMs = c.getLong(7),
                            fastHash = c.getString(8),
                            container = if (c.isNull(9)) null else c.getString(9),
                            updatedAtMs = c.getLong(10),
                            year = if (c.isNull(21)) null else c.getInt(21),
                            season = if (c.isNull(22)) null else c.getInt(22),
                            episode = if (c.isNull(23)) null else c.getInt(23),
                            tmdbId = if (c.isNull(24)) null else c.getLong(24),
                            anilistId = if (c.isNull(25)) null else c.getLong(25),
                            rating = if (c.isNull(26)) null else c.getDouble(26),
                            overview = if (c.isNull(27)) null else c.getString(27),
                            genres = genres,
                            posterUrl = if (c.isNull(29)) null else c.getString(29),
                            backdropUrl = if (c.isNull(30)) null else c.getString(30),
                            thumbnailUrl = if (c.isNull(31)) null else c.getString(31),
                            matchSource = if (c.isNull(32)) null else c.getString(32)
                        ),
                        deviceId = ownerId,
                        deviceName = if (isLocal) localName else (c.getString(12) ?: "Unknown"),
                        devicePlatform = if (isLocal) "android" else (c.getString(13) ?: "linux"),
                        online = if (isLocal) true else (c.getInt(14) != 0 && MuxyDefaults.isPeerFresh(c.getLong(15))),
                        lastSeenMs = if (isLocal) System.currentTimeMillis() else c.getLong(15),
                        isLocal = isLocal,
                        progress = progress
                    )
                )
            }
        }
        return out
    }

    fun createPairPin(pin: String, expiresAtMs: Long) {
        writableDatabase.execSQL(
            "DELETE FROM pair_sessions WHERE expires_at_ms < ? OR used = 1",
            arrayOf<Any>(System.currentTimeMillis())
        )
        writableDatabase.execSQL(
            "INSERT INTO pair_sessions (pin, expires_at_ms, used) VALUES (?, ?, 0)",
            arrayOf<Any>(pin, expiresAtMs)
        )
    }

    fun consumePairPin(pin: String): Boolean {
        val db = writableDatabase
        val stmt = db.compileStatement(
            "UPDATE pair_sessions SET used=1 WHERE pin=? AND used=0 AND expires_at_ms>=?"
        )
        stmt.bindString(1, pin.trim())
        stmt.bindLong(2, System.currentTimeMillis())
        return stmt.executeUpdateDelete() > 0
    }

    fun upsertPeer(peer: PeerDevice) {
        val arr = JSONArray(peer.addresses).toString()
        writableDatabase.execSQL(
            """
            INSERT INTO peers (id, name, platform, addresses_json, auth_token, online, last_seen_ms, catalog_cursor_ms, version)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                name=excluded.name,
                platform=excluded.platform,
                addresses_json=excluded.addresses_json,
                auth_token=excluded.auth_token,
                online=excluded.online,
                last_seen_ms=excluded.last_seen_ms,
                version=excluded.version
            """.trimIndent(),
            arrayOf<Any>(
                peer.id,
                peer.name,
                peer.platform,
                arr,
                peer.authToken,
                if (peer.online) 1 else 0,
                peer.lastSeenMs,
                peer.catalogCursorMs,
                peer.version
            )
        )
    }

    fun listPeers(): List<PeerDevice> {
        val out = mutableListOf<PeerDevice>()
        readableDatabase.rawQuery(
            "SELECT id, name, platform, addresses_json, auth_token, online, last_seen_ms, catalog_cursor_ms, version FROM peers ORDER BY online DESC, name COLLATE NOCASE ASC",
            null
        ).use { c ->
            while (c.moveToNext()) {
                val arr = JSONArray(c.getString(3))
                val addrs = (0 until arr.length()).map { arr.getString(it) }
                val lastSeen = c.getLong(6)
                out.add(
                    PeerDevice(
                        id = c.getString(0),
                        name = c.getString(1),
                        platform = c.getString(2),
                        addresses = addrs,
                        authToken = c.getString(4),
                        online = c.getInt(5) != 0 && MuxyDefaults.isPeerFresh(lastSeen),
                        lastSeenMs = lastSeen,
                        catalogCursorMs = c.getLong(7),
                        version = c.getString(8)
                    )
                )
            }
        }
        return out
    }

    fun findPeerByToken(token: String): PeerDevice? =
        listPeers().firstOrNull { it.authToken == token }

    fun setPeerStatus(peerId: String, online: Boolean, lastSeenMs: Long? = null) {
        if (lastSeenMs != null) {
            writableDatabase.execSQL(
                "UPDATE peers SET online=?, last_seen_ms=? WHERE id=?",
                arrayOf<Any>(if (online) 1 else 0, lastSeenMs, peerId)
            )
        } else {
            writableDatabase.execSQL(
                "UPDATE peers SET online=? WHERE id=?",
                arrayOf<Any>(if (online) 1 else 0, peerId)
            )
        }
    }

    fun markPeerOfflineIfStale(peerId: String) {
        val cutoff = System.currentTimeMillis() - MuxyDefaults.PEER_ONLINE_TTL_MS
        writableDatabase.execSQL(
            "UPDATE peers SET online=0 WHERE id=? AND last_seen_ms < ?",
            arrayOf<Any>(peerId, cutoff)
        )
    }

    fun setPeerCursor(peerId: String, cursorMs: Long) {
        writableDatabase.execSQL(
            "UPDATE peers SET catalog_cursor_ms=? WHERE id=?",
            arrayOf<Any>(cursorMs, peerId)
        )
    }

    fun removePeer(peerId: String) {
        writableDatabase.execSQL("DELETE FROM items WHERE owner_device_id=?", arrayOf<Any>(peerId))
        writableDatabase.execSQL("DELETE FROM peers WHERE id=?", arrayOf<Any>(peerId))
    }

    fun findPeerById(peerId: String): PeerDevice? =
        listPeers().firstOrNull { it.id == peerId }

    fun findLocalItemWithFolder(itemId: String): Pair<MediaItem, SharedFolder>? {
        readableDatabase.rawQuery(
            """
            SELECT i.id, i.canonical_key, i.folder_id, i.relative_path, i.title, i.category,
                   i.size_bytes, i.mtime_ms, i.fast_hash, i.container, i.updated_at_ms,
                   f.label, f.path, f.category
            FROM items i
            INNER JOIN folders f ON f.id = i.folder_id
            WHERE i.id=? AND i.owner_device_id=? AND i.deleted=0
            """.trimIndent(),
            arrayOf(itemId, deviceId())
        ).use { c ->
            if (!c.moveToFirst()) return null
            val item = MediaItem(
                id = c.getString(0),
                canonicalKey = c.getString(1),
                folderId = c.getString(2),
                relativePath = c.getString(3),
                title = c.getString(4),
                category = FolderCategory.fromWire(c.getString(5)),
                sizeBytes = c.getLong(6),
                mtimeMs = c.getLong(7),
                fastHash = c.getString(8),
                container = if (c.isNull(9)) null else c.getString(9),
                updatedAtMs = c.getLong(10)
            )
            val folder = SharedFolder(
                id = item.folderId,
                label = c.getString(11),
                path = c.getString(12),
                category = FolderCategory.fromWire(c.getString(13))
            )
            return item to folder
        }
    }

    fun getProgress(canonicalKey: String): WatchProgress? {
        readableDatabase.rawQuery(
            "SELECT canonical_key, position_ms, duration_ms, watched, updated_at_ms, updated_by_device_id FROM watch_progress WHERE canonical_key=?",
            arrayOf(canonicalKey)
        ).use { c ->
            if (!c.moveToFirst()) return null
            return WatchProgress(
                canonicalKey = c.getString(0),
                positionMs = c.getLong(1),
                durationMs = c.getLong(2),
                watched = c.getInt(3) != 0,
                updatedAtMs = c.getLong(4),
                updatedByDeviceId = c.getString(5)
            )
        }
    }

    fun allProgress(): List<WatchProgress> {
        val out = mutableListOf<WatchProgress>()
        readableDatabase.rawQuery(
            "SELECT canonical_key, position_ms, duration_ms, watched, updated_at_ms, updated_by_device_id FROM watch_progress ORDER BY updated_at_ms DESC",
            null
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    WatchProgress(
                        canonicalKey = c.getString(0),
                        positionMs = c.getLong(1),
                        durationMs = c.getLong(2),
                        watched = c.getInt(3) != 0,
                        updatedAtMs = c.getLong(4),
                        updatedByDeviceId = c.getString(5)
                    )
                )
            }
        }
        return out
    }

    fun upsertProgressLww(incoming: WatchProgress): Boolean {
        val existing = getProgress(incoming.canonicalKey)
        if (existing != null && !MuxyStreamHelpers.lwwWins(incoming, existing)) {
            return false
        }
        writableDatabase.execSQL(
            """
            INSERT INTO watch_progress (canonical_key, position_ms, duration_ms, watched, updated_at_ms, updated_by_device_id)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(canonical_key) DO UPDATE SET
                position_ms=excluded.position_ms,
                duration_ms=excluded.duration_ms,
                watched=excluded.watched,
                updated_at_ms=excluded.updated_at_ms,
                updated_by_device_id=excluded.updated_by_device_id
            """.trimIndent(),
            arrayOf<Any>(
                incoming.canonicalKey,
                incoming.positionMs,
                incoming.durationMs,
                if (incoming.watched) 1 else 0,
                incoming.updatedAtMs,
                incoming.updatedByDeviceId
            )
        )
        return true
    }

    fun mergeProgressLww(incoming: List<WatchProgress>): List<WatchProgress> {
        incoming.forEach { upsertProgressLww(it) }
        return allProgress()
    }

    fun insertTransferJob(job: TransferJob) {
        writableDatabase.execSQL(
            """
            INSERT INTO transfer_jobs (
                id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                updated_at_ms, concurrency, direction
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """.trimIndent(),
            arrayOf<Any?>(
                job.id, job.itemId, job.canonicalKey, job.peerId, job.peerName,
                job.fileName, job.title, job.category.wire, job.destPath, job.partPath,
                job.totalBytes, job.chunkSize, job.totalChunks, job.completedChunks,
                job.downloadedBytes, job.speedBps, job.etaSeconds, job.status.wire,
                job.error, job.createdAtMs, job.updatedAtMs, job.concurrency, job.direction
            )
        )
    }

    fun upsertUploadJob(
        peerId: String,
        peerName: String,
        transferId: String,
        itemId: String,
        title: String,
        fileName: String,
        totalBytes: Long,
        transferredBytes: Long,
        speedBps: Long,
        etaSeconds: Long?,
        status: TransferStatus,
        concurrency: Int
    ) {
        val rowId = "up-$peerId-$transferId"
        val now = System.currentTimeMillis()
        val safeDone = transferredBytes.coerceIn(0L, totalBytes.coerceAtLeast(transferredBytes))
        writableDatabase.execSQL(
            """
            INSERT INTO transfer_jobs (
                id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                updated_at_ms, concurrency, direction
            ) VALUES (?, ?, '', ?, ?, ?, ?, 'personal', '', '', ?, 4194304, 0, 0, ?, ?, ?, ?, NULL, ?, ?, ?, 'upload')
            ON CONFLICT(id) DO UPDATE SET
                peer_name=excluded.peer_name,
                total_bytes=CASE WHEN excluded.total_bytes > 0 THEN excluded.total_bytes ELSE transfer_jobs.total_bytes END,
                downloaded_bytes=excluded.downloaded_bytes,
                speed_bps=excluded.speed_bps,
                eta_seconds=excluded.eta_seconds,
                status=excluded.status,
                concurrency=excluded.concurrency,
                updated_at_ms=excluded.updated_at_ms
            """.trimIndent(),
            arrayOf<Any?>(
                rowId, itemId, peerId, peerName, fileName, title,
                totalBytes, safeDone, speedBps, etaSeconds, status.wire,
                now, now, concurrency.coerceAtLeast(1)
            )
        )
    }

    fun saveTransferManifest(jobId: String, totalBytes: Long, chunkSize: Int, chunks: List<TransferChunkPlan>) {
        val db = writableDatabase
        db.beginTransaction()
        try {
            db.execSQL(
                "UPDATE transfer_jobs SET total_bytes=?, chunk_size=?, total_chunks=?, updated_at_ms=? WHERE id=?",
                arrayOf<Any>(totalBytes, chunkSize, chunks.size, System.currentTimeMillis(), jobId)
            )
            for (ch in chunks) {
                db.execSQL(
                    "INSERT OR IGNORE INTO transfer_chunks (job_id, chunk_index, offset_bytes, length_bytes, expected_blake3, done) VALUES (?, ?, ?, ?, ?, 0)",
                    arrayOf<Any?>(jobId, ch.index, ch.offset, ch.length, ch.blake3)
                )
            }
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun listTransferChunks(jobId: String): List<Pair<TransferChunkPlan, Boolean>> {
        val out = mutableListOf<Pair<TransferChunkPlan, Boolean>>()
        readableDatabase.rawQuery(
            "SELECT chunk_index, offset_bytes, length_bytes, expected_blake3, done FROM transfer_chunks WHERE job_id=? ORDER BY chunk_index ASC",
            arrayOf(jobId)
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    TransferChunkPlan(
                        index = c.getInt(0),
                        offset = c.getLong(1),
                        length = c.getLong(2),
                        blake3 = if (c.isNull(3)) null else c.getString(3)
                    ) to (c.getInt(4) != 0)
                )
            }
        }
        return out
    }

    fun markTransferChunkDone(
        jobId: String,
        chunkIndex: Int,
        completedChunks: Int,
        downloadedBytes: Long,
        speedBps: Long,
        etaSeconds: Long?
    ) {
        val db = writableDatabase
        db.beginTransaction()
        try {
            db.execSQL(
                "UPDATE transfer_chunks SET done=1 WHERE job_id=? AND chunk_index=?",
                arrayOf<Any>(jobId, chunkIndex)
            )
            db.execSQL(
                "UPDATE transfer_jobs SET completed_chunks=?, downloaded_bytes=?, speed_bps=?, eta_seconds=?, updated_at_ms=? WHERE id=?",
                arrayOf<Any?>(completedChunks, downloadedBytes, speedBps, etaSeconds, System.currentTimeMillis(), jobId)
            )
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun updateTransferStatus(jobId: String, status: TransferStatus, error: String? = null) {
        val resetSpeed = status == TransferStatus.PAUSED || status == TransferStatus.FAILED || status == TransferStatus.CANCELLED
        if (resetSpeed) {
            writableDatabase.execSQL(
                "UPDATE transfer_jobs SET status=?, error=?, speed_bps=0, eta_seconds=NULL, updated_at_ms=? WHERE id=?",
                arrayOf<Any?>(status.wire, error, System.currentTimeMillis(), jobId)
            )
        } else {
            writableDatabase.execSQL(
                "UPDATE transfer_jobs SET status=?, error=?, updated_at_ms=? WHERE id=?",
                arrayOf<Any?>(status.wire, error, System.currentTimeMillis(), jobId)
            )
        }
    }

    fun markTransferCompleted(jobId: String, destPath: String) {
        writableDatabase.execSQL(
            "UPDATE transfer_jobs SET status='completed', dest_path=?, downloaded_bytes=total_bytes, completed_chunks=total_chunks, speed_bps=0, eta_seconds=0, error=NULL, updated_at_ms=? WHERE id=?",
            arrayOf<Any>(destPath, System.currentTimeMillis(), jobId)
        )
    }

    fun recoverInterruptedTransfers() {
        writableDatabase.execSQL(
            "UPDATE transfer_jobs SET status='paused', speed_bps=0, eta_seconds=NULL, updated_at_ms=? WHERE direction='download' AND status IN ('queued', 'running', 'verifying')",
            arrayOf<Any>(System.currentTimeMillis())
        )
    }

    fun getTransferJob(jobId: String): TransferJob? =
        listTransferJobs().firstOrNull { it.id == jobId }

    fun listTransferJobs(): List<TransferJob> {
        val out = mutableListOf<TransferJob>()
        readableDatabase.rawQuery(
            """
            SELECT id, item_id, canonical_key, peer_id, peer_name, file_name, title, category,
                   dest_path, part_path, total_bytes, chunk_size, total_chunks, completed_chunks,
                   downloaded_bytes, speed_bps, eta_seconds, status, error, created_at_ms,
                   updated_at_ms, concurrency, direction
            FROM transfer_jobs ORDER BY updated_at_ms DESC
            """.trimIndent(),
            null
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    TransferJob(
                        id = c.getString(0),
                        itemId = c.getString(1),
                        canonicalKey = c.getString(2),
                        peerId = c.getString(3),
                        peerName = c.getString(4),
                        fileName = c.getString(5),
                        title = c.getString(6),
                        category = FolderCategory.fromWire(c.getString(7)),
                        destPath = c.getString(8),
                        partPath = c.getString(9),
                        totalBytes = c.getLong(10),
                        chunkSize = c.getInt(11),
                        totalChunks = c.getInt(12),
                        completedChunks = c.getInt(13),
                        downloadedBytes = c.getLong(14),
                        speedBps = c.getLong(15),
                        etaSeconds = if (c.isNull(16)) null else c.getLong(16),
                        status = TransferStatus.fromWire(c.getString(17)),
                        error = if (c.isNull(18)) null else c.getString(18),
                        createdAtMs = c.getLong(19),
                        updatedAtMs = c.getLong(20),
                        concurrency = c.getInt(21),
                        direction = if (c.isNull(22)) "download" else c.getString(22)
                    )
                )
            }
        }
        return out
    }

    fun deleteTransferJob(jobId: String) {
        writableDatabase.execSQL("DELETE FROM transfer_chunks WHERE job_id=?", arrayOf<Any>(jobId))
        writableDatabase.execSQL("DELETE FROM transfer_jobs WHERE id=?", arrayOf<Any>(jobId))
    }
}
