package io.github.maya69.muxy

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import android.os.Build
import org.json.JSONArray
import java.util.UUID

class MuxyDb(context: Context) : SQLiteOpenHelper(context, "muxy.sqlite", null, 1) {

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

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) = Unit

    fun deviceId(): String = getMeta("device_id") ?: "mx-android"
    fun deviceName(): String = getMeta("device_name") ?: "Android Device"

    private fun getMeta(key: String): String? {
        readableDatabase.rawQuery("SELECT value FROM meta WHERE key=?", arrayOf(key)).use { c ->
            return if (c.moveToFirst()) c.getString(0) else null
        }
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
                   i.owner_device_id, p.name, p.platform, p.online, p.last_seen_ms
            FROM items i
            LEFT JOIN peers p ON p.id = i.owner_device_id
            WHERE i.deleted = 0
            ORDER BY i.title COLLATE NOCASE ASC
            """.trimIndent(),
            null
        ).use { c ->
            while (c.moveToNext()) {
                val ownerId = c.getString(11)
                val isLocal = ownerId == localId
                out.add(
                    CatalogEntry(
                        item = MediaItem(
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
                        ),
                        deviceId = ownerId,
                        deviceName = if (isLocal) localName else (c.getString(12) ?: "Unknown"),
                        devicePlatform = if (isLocal) "android" else (c.getString(13) ?: "linux"),
                        online = if (isLocal) true else c.getInt(14) != 0,
                        lastSeenMs = if (isLocal) System.currentTimeMillis() else c.getLong(15),
                        isLocal = isLocal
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
                out.add(
                    PeerDevice(
                        id = c.getString(0),
                        name = c.getString(1),
                        platform = c.getString(2),
                        addresses = addrs,
                        authToken = c.getString(4),
                        online = c.getInt(5) != 0,
                        lastSeenMs = c.getLong(6),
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
}
