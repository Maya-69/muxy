package io.github.maya69.muxy

import android.content.Context
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import android.os.ParcelFileDescriptor
import androidx.core.app.NotificationCompat
import fi.iki.elonen.NanoHTTPD
import org.json.JSONArray
import org.json.JSONObject
import java.io.FileInputStream
import java.io.FilterInputStream
import java.io.InputStream
import java.io.OutputStream
import java.io.PrintWriter
import java.io.BufferedWriter
import java.io.OutputStreamWriter
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap

class MuxyHostService : Service() {

    private var server: EmbeddedMuxyServer? = null
    private lateinit var db: MuxyDb

    override fun onCreate() {
        super.onCreate()
        db = MuxyDb.getInstance(this)
        ensureNotificationChannel()
        startForeground(NOTIF_ID, buildNotification())
        server = EmbeddedMuxyServer(this, db, MuxyDefaults.DEFAULT_PORT).also {
            try {
                it.start(NanoHTTPD.SOCKET_READ_TIMEOUT, false)
                isRunning = true
                lastError = null
                android.util.Log.i("MuxyHost", "Listening on port ${MuxyDefaults.DEFAULT_PORT}")
            } catch (e: Exception) {
                isRunning = false
                lastError = e.message ?: "Failed to bind port ${MuxyDefaults.DEFAULT_PORT}"
                android.util.Log.e("MuxyHost", "Failed to start host server", e)
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        return START_STICKY
    }

    override fun onDestroy() {
        server?.stop()
        server = null
        isRunning = false
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Muxy Peer Host",
                NotificationManager.IMPORTANCE_LOW
            )
            getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        }
    }

    private fun buildNotification(): Notification =
        NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle("Muxy is active")
            .setContentText("Sharing library on port ${MuxyDefaults.DEFAULT_PORT}")
            .setSmallIcon(android.R.drawable.stat_sys_upload_done)
            .setOngoing(true)
            .build()

    companion object {
        private const val CHANNEL_ID = "muxy_host"
        private const val NOTIF_ID = 4782
        private const val UPLOAD_TTL_MS = 15_000L
        @Volatile
        var isRunning: Boolean = false
        @Volatile
        var lastError: String? = null
        private val activeUploads = ConcurrentHashMap<String, TransferJob>()

        fun recordUpload(db: MuxyDb, peerId: String, peerName: String, body: JSONObject) {
            val transferId = body.optString("transferId", "").ifBlank { return }
            val status = TransferStatus.fromWire(body.optString("status", "running"))
            val total = body.optLong("totalBytes", 0L).coerceAtLeast(0L)
            val transferred = body.optLong("transferredBytes", 0L).coerceIn(0L, total.coerceAtLeast(0L))
            val eta = if (body.has("etaSeconds") && !body.isNull("etaSeconds")) body.optLong("etaSeconds") else null
            // Persist directly in SQLite so uploads stay visible when paused, failed, sending, or completed!
            db.upsertUploadJob(
                peerId = peerId,
                peerName = peerName,
                transferId = transferId,
                itemId = body.optString("itemId", ""),
                title = body.optString("title", "Transfer"),
                fileName = body.optString("fileName", ""),
                totalBytes = total,
                transferredBytes = transferred,
                speedBps = body.optLong("speedBps", 0L).coerceAtLeast(0L),
                etaSeconds = eta,
                status = status,
                concurrency = body.optInt("concurrency", 1).coerceAtLeast(1)
            )
        }

        fun startSafely(context: Context): Boolean = try {
            val intent = Intent(context, MuxyHostService::class.java)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
            true
        } catch (e: Exception) {
            lastError = e.message ?: "Could not start host service"
            android.util.Log.e("MuxyHost", "startForegroundService failed", e)
            false
        }
    }
}

private class PfdLimitedInputStream(
    private val pfd: ParcelFileDescriptor?,
    source: InputStream,
    private var remaining: Long
) : FilterInputStream(source) {
    override fun read(): Int {
        if (remaining <= 0L) return -1
        val b = super.read()
        if (b != -1) remaining--
        return b
    }

    override fun read(buffer: ByteArray, offset: Int, len: Int): Int {
        if (remaining <= 0L) return -1
        val toRead = minOf(len.toLong(), remaining).toInt()
        val n = super.read(buffer, offset, toRead)
        if (n > 0) remaining -= n.toLong()
        return n
    }

    override fun close() {
        try {
            super.close()
        } finally {
            try {
                pfd?.close()
            } catch (_: Exception) {
            }
        }
    }
}

/**
 * High-throughput NanoHTTPD Response that blasts 512 KiB chunks directly from the
 * underlying FileDescriptor/stream instead of NanoHTTPD's hardcoded 16 KiB loop.
 * Dramatically speeds up LAN/Tailscale video playback and seeking (32x fewer syscalls).
 */
private class FastStreamResponse(
    status: NanoHTTPD.Response.IStatus,
    mimeType: String,
    private val stream: InputStream,
    private val length: Long,
    private val extraHeaders: Map<String, String> = emptyMap()
) : NanoHTTPD.Response(status, mimeType, stream, length) {
    init {
        setGzipEncoding(false)
        setKeepAlive(true)
        extraHeaders.forEach { (k, v) -> addHeader(k, v) }
    }

    override fun send(outputStream: OutputStream) {
        val pw = PrintWriter(BufferedWriter(OutputStreamWriter(outputStream, Charsets.ISO_8859_1)), false)
        try {
            pw.append("HTTP/1.1 ").append(status.description).append(" \r\n")
            if (mimeType != null) {
                printHeader(pw, "Content-Type", mimeType)
            }
            printHeader(pw, "Content-Length", length.toString())
            printHeader(pw, "Accept-Ranges", "bytes")
            extraHeaders.forEach { (k, v) -> printHeader(pw, k, v) }
            printHeader(pw, "Connection", "keep-alive")
            pw.append("\r\n")
            pw.flush()

            val buf = ByteArray(512 * 1024)
            var remaining = length
            while (remaining > 0L) {
                val toRead = minOf(buf.size.toLong(), remaining).toInt()
                val n = stream.read(buf, 0, toRead)
                if (n <= 0) break
                outputStream.write(buf, 0, n)
                remaining -= n.toLong()
            }
            outputStream.flush()
        } catch (_: Exception) {
            // Client disconnected or seeked away
        } finally {
            try {
                stream.close()
            } catch (_: Exception) {
            }
        }
    }
}

private data class CachedSafFile(
    val uri: Uri,
    val length: Long,
    val name: String,
    val folderPath: String,
    val relativePath: String,
    val cachedAtMs: Long
)

private class EmbeddedMuxyServer(
    private val context: Context,
    private val db: MuxyDb,
    port: Int
) : NanoHTTPD(port) {

    private val rng = SecureRandom()
    private val safCache = ConcurrentHashMap<String, CachedSafFile>()
    private val safCacheTtlMs = 60_000L

    private fun json(status: Response.IStatus, obj: Any): Response =
        newFixedLengthResponse(status, "application/json", obj.toString())

    private fun err(status: Response.IStatus, code: String, message: String): Response =
        json(status, JSONObject().apply {
            put("code", code)
            put("message", message)
        })

    private fun authorized(session: IHTTPSession, allowQueryToken: Boolean = false): PeerDevice? {
        val headerTok = session.headers["authorization"]?.removePrefix("Bearer ")?.trim()
        val token = if (!headerTok.isNullOrEmpty()) {
            headerTok
        } else if (allowQueryToken) {
            session.parameters["token"]?.firstOrNull()?.trim()
        } else {
            null
        }
        if (token.isNullOrEmpty()) return null
        return db.findPeerByToken(token)
    }

    private fun mintToken(): String {
        val bytes = ByteArray(32)
        rng.nextBytes(bytes)
        return bytes.joinToString("") { "%02x".format(it) }
    }

    private fun resolveSafFileCached(
        itemId: String,
        folderUriStr: String,
        relativePath: String
    ): CachedSafFile? {
        val now = System.currentTimeMillis()
        val hit = safCache[itemId]
        if (hit != null &&
            hit.folderPath == folderUriStr &&
            hit.relativePath == relativePath &&
            (now - hit.cachedAtMs) < safCacheTtlMs
        ) {
            return hit
        }
        var current = DocumentFile.fromTreeUri(context, Uri.parse(folderUriStr)) ?: return null
        val parts = relativePath.replace('\\', '/').split('/').filter { it.isNotEmpty() && it != "." }
        for (part in parts) {
            if (part == "..") return null
            current = current.findFile(part) ?: return null
        }
        if (!current.isFile) return null
        val resolved = CachedSafFile(
            uri = current.uri,
            length = current.length(),
            name = current.name ?: relativePath.substringAfterLast('/'),
            folderPath = folderUriStr,
            relativePath = relativePath,
            cachedAtMs = now
        )
        safCache[itemId] = resolved
        return resolved
    }

    override fun serve(session: IHTTPSession): Response {
        val path = session.uri
        return when {
            path == "/api/v1/health" && session.method == Method.GET -> json(
                Response.Status.OK,
                JSONObject().apply {
                    put("app", "muxy")
                    put("version", BuildConfig.VERSION_NAME)
                    put("protocolVersion", MuxyDefaults.PROTOCOL_VERSION)
                    put("deviceId", db.deviceId())
                    put("deviceName", db.deviceName())
                    put("platform", "android")
                }
            )

            path == "/api/v1/pair/challenge" && session.method == Method.POST -> {
                val files = HashMap<String, String>()
                session.parseBody(files)
                val body = JSONObject(files["postData"] ?: "{}")
                val pin = body.optString("pin", "")
                if (!db.consumePairPin(pin)) {
                    return err(Response.Status.FORBIDDEN, "PAIR_CODE_INVALID", "Invalid or expired pairing PIN.")
                }
                val token = mintToken()
                val addrsArr = body.optJSONArray("peerAddresses") ?: JSONArray()
                val peer = PeerDevice(
                    id = body.getString("peerDeviceId"),
                    name = body.optString("peerDeviceName", "Peer"),
                    platform = body.optString("peerPlatform", "linux"),
                    addresses = (0 until addrsArr.length()).map { addrsArr.getString(it) },
                    authToken = token,
                    online = true,
                    lastSeenMs = System.currentTimeMillis(),
                    version = body.optString("peerVersion", BuildConfig.VERSION_NAME)
                )
                db.upsertPeer(peer)
                json(
                    Response.Status.OK,
                    JSONObject().apply {
                        put("token", token)
                        put("device", JSONObject().apply {
                            put("id", db.deviceId())
                            put("name", db.deviceName())
                            put("platform", "android")
                            put("online", true)
                            put("lastSeenMs", System.currentTimeMillis())
                            put("addresses", JSONArray(MuxyPeerClient.localAddresses()))
                            put("canHost", true)
                            put("version", BuildConfig.VERSION_NAME)
                        })
                    }
                )
            }

            path == "/api/v1/device" && session.method == Method.GET -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                json(Response.Status.OK, JSONObject().apply {
                    put("id", db.deviceId())
                    put("name", db.deviceName())
                    put("platform", "android")
                    put("online", true)
                    put("lastSeenMs", System.currentTimeMillis())
                    put("addresses", JSONArray(MuxyPeerClient.localAddresses()))
                    put("canHost", true)
                    put("version", BuildConfig.VERSION_NAME)
                })
            }

            path == "/api/v1/heartbeat" && session.method == Method.POST -> {
                val peer = authorized(session) ?: return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                db.setPeerStatus(peer.id, true, System.currentTimeMillis())
                json(Response.Status.OK, JSONObject().apply {
                    put("deviceId", db.deviceId())
                    put("sentAtMs", System.currentTimeMillis())
                    put("catalogUpdatedAtMs", db.localCatalogUpdatedAt())
                })
            }

            path == "/api/v1/folders" && session.method == Method.GET -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val arr = JSONArray()
                db.listFolders().forEach { f ->
                    arr.put(JSONObject().apply {
                        put("id", f.id)
                        put("label", f.label)
                        put("path", f.path)
                        put("category", f.category.wire)
                        put("itemCount", f.itemCount)
                    })
                }
                json(Response.Status.OK, arr)
            }

            path == "/api/v1/catalog" && session.method == Method.GET -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val since = session.parameters["since"]?.firstOrNull()?.toLongOrNull() ?: 0L
                val (items, deleted) = db.localCatalogDelta(since)
                var maxTs = since
                val arr = JSONArray()
                items.forEach { it ->
                    if (it.updatedAtMs > maxTs) maxTs = it.updatedAtMs
                    arr.put(JSONObject().apply {
                        put("id", it.id)
                        put("canonicalKey", it.canonicalKey)
                        put("folderId", it.folderId)
                        put("relativePath", it.relativePath)
                        put("title", it.title)
                        put("category", it.category.wire)
                        put("sizeBytes", it.sizeBytes)
                        put("mtimeMs", it.mtimeMs)
                        put("fastHash", it.fastHash)
                        put("container", it.container)
                        put("updatedAtMs", it.updatedAtMs)
                        it.year?.let { y -> put("year", y) }
                        it.season?.let { s -> put("season", s) }
                        it.episode?.let { e -> put("episode", e) }
                        it.tmdbId?.let { id -> put("tmdbId", id) }
                        it.anilistId?.let { id -> put("anilistId", id) }
                        it.rating?.let { r -> put("rating", r) }
                        it.overview?.let { ov -> put("overview", ov) }
                        if (it.genres.isNotEmpty()) put("genres", JSONArray(it.genres))
                        it.posterUrl?.let { u -> put("posterUrl", u) }
                        it.backdropUrl?.let { u -> put("backdropUrl", u) }
                        it.thumbnailUrl?.let { u -> put("thumbnailUrl", u) }
                        it.matchSource?.let { ms -> put("matchSource", ms) }
                    })
                }
                json(Response.Status.OK, JSONObject().apply {
                    put("cursorMs", maxTs)
                    put("items", arr)
                    put("deletedIds", JSONArray(deleted))
                })
            }

            path == "/api/v1/config/tmdb-key" && session.method == Method.GET -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val k = db.getMeta("tmdb_api_key")?.takeIf { it.isNotBlank() && it != "your_tmdb_api_key_here" }
                json(Response.Status.OK, JSONObject().apply {
                    put("tmdbApiKey", k ?: JSONObject.NULL)
                })
            }

            path == "/api/v1/metadata/shared" && session.method == Method.GET -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val outArr = JSONArray()
                db.mergedCatalog().forEach { entry ->
                    val it = entry.item
                    if (!it.posterUrl.isNullOrBlank() || it.tmdbId != null || it.anilistId != null) {
                        outArr.put(JSONObject().apply {
                            put("itemId", it.id)
                            put("canonicalKey", it.canonicalKey)
                            put("title", it.title)
                            it.year?.let { y -> put("year", y) }
                            it.season?.let { s -> put("season", s) }
                            it.episode?.let { e -> put("episode", e) }
                            it.tmdbId?.let { id -> put("tmdbId", id) }
                            it.anilistId?.let { id -> put("anilistId", id) }
                            it.rating?.let { r -> put("rating", r) }
                            it.overview?.let { ov -> put("overview", ov) }
                            if (it.genres.isNotEmpty()) put("genres", JSONArray(it.genres))
                            it.posterUrl?.let { u -> put("posterUrl", u) }
                            it.backdropUrl?.let { u -> put("backdropUrl", u) }
                            it.thumbnailUrl?.let { u -> put("thumbnailUrl", u) }
                            it.matchSource?.let { ms -> put("matchSource", ms) }
                        })
                    }
                }
                json(Response.Status.OK, outArr)
            }

            path.startsWith("/api/v1/transfer/manifest/") && session.method == Method.GET -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val itemId = path.removePrefix("/api/v1/transfer/manifest/").trim()
                val (item, folder) = db.findLocalItemWithFolder(itemId)
                    ?: return err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "Media item not found")
                val doc = resolveSafFileCached(itemId, folder.path, item.relativePath)
                    ?: return err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "File missing on Android storage")
                val totalLen = doc.length
                val requestedChunk = session.parameters["chunkSize"]?.firstOrNull()?.toIntOrNull()
                val chunkSize = MuxyTransferHelpers.clampChunkSize(requestedChunk)
                val chunks = MuxyTransferHelpers.planChunks(totalLen, chunkSize)
                val fileName = doc.name
                json(
                    Response.Status.OK,
                    MuxyTransferHelpers.manifestToJson(
                        itemId = item.id,
                        fileName = fileName,
                        totalBytes = totalLen,
                        chunkSize = chunkSize,
                        fastHash = item.fastHash,
                        chunks = chunks
                    )
                )
            }

            path == "/api/v1/transfers/report" && session.method == Method.POST -> {
                val peer = authorized(session) ?: return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val files = HashMap<String, String>()
                session.parseBody(files)
                val body = JSONObject(files["postData"] ?: "{}")
                MuxyHostService.recordUpload(db, peer.id, peer.name, body)
                newFixedLengthResponse(Response.Status.NO_CONTENT, "text/plain", "")
            }

            path.startsWith("/api/v1/stream/") && session.method == Method.GET -> {
                if (authorized(session, allowQueryToken = true) == null) {
                    return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                }
                val itemId = path.removePrefix("/api/v1/stream/").trim()
                val (item, folder) = db.findLocalItemWithFolder(itemId)
                    ?: return err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "Media item not found")
                var doc = resolveSafFileCached(itemId, folder.path, item.relativePath)
                    ?: return err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "File missing on Android storage")
                val mime = MuxyStreamHelpers.contentTypeForExt(item.container)
                val rangeHeader = session.headers["range"]

                // Use ParcelFileDescriptor + FileChannel.position() for instant O(1) kernel seek on SAF!
                var pfd = try {
                    context.contentResolver.openFileDescriptor(doc.uri, "r")
                } catch (_: Exception) {
                    // Cache entry may be stale if file moved/replaced — re-resolve once
                    safCache.remove(itemId)
                    doc = resolveSafFileCached(itemId, folder.path, item.relativePath)
                        ?: return err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "File missing on Android storage")
                    try {
                        context.contentResolver.openFileDescriptor(doc.uri, "r")
                    } catch (_: Exception) {
                        null
                    }
                }
                val totalLen = doc.length

                if (rangeHeader != null) {
                    val range = MuxyStreamHelpers.parseByteRange(rangeHeader, totalLen)
                    if (range == null) {
                        try { pfd?.close() } catch (_: Exception) {}
                        return err(Response.Status.RANGE_NOT_SATISFIABLE, "INVALID_RANGE", "Requested range out of bounds")
                    }
                    val input: InputStream = if (pfd != null) {
                        val fis = FileInputStream(pfd.fileDescriptor)
                        fis.channel.position(range.start)
                        PfdLimitedInputStream(pfd, fis, range.length)
                    } else {
                        val stream = context.contentResolver.openInputStream(doc.uri)
                            ?: return err(Response.Status.NOT_FOUND, "PERMISSION_DENIED", "Cannot open file stream")
                        var skipped = 0L
                        while (skipped < range.start) {
                            val s = stream.skip(range.start - skipped)
                            if (s <= 0L) break
                            skipped += s
                        }
                        PfdLimitedInputStream(null, stream, range.length)
                    }
                    FastStreamResponse(
                        Response.Status.PARTIAL_CONTENT,
                        mime,
                        input,
                        range.length,
                        mapOf("Content-Range" to "bytes ${range.start}-${range.end}/$totalLen")
                    )
                } else {
                    val input: InputStream = if (pfd != null) {
                        PfdLimitedInputStream(pfd, FileInputStream(pfd.fileDescriptor), totalLen)
                    } else {
                        context.contentResolver.openInputStream(doc.uri)
                            ?: return err(Response.Status.NOT_FOUND, "PERMISSION_DENIED", "Cannot open file stream")
                    }
                    FastStreamResponse(Response.Status.OK, mime, input, totalLen)
                }
            }

            path == "/api/v1/progress/sync" && session.method == Method.POST -> {
                if (authorized(session) == null) return err(Response.Status.UNAUTHORIZED, "AUTH_EXPIRED", "Unauthorized")
                val files = HashMap<String, String>()
                session.parseBody(files)
                val arr = JSONArray(files["postData"] ?: "[]")
                val incoming = mutableListOf<WatchProgress>()
                for (i in 0 until arr.length()) {
                    val o = arr.getJSONObject(i)
                    incoming.add(
                        WatchProgress(
                            canonicalKey = o.getString("canonicalKey"),
                            positionMs = o.getLong("positionMs"),
                            durationMs = o.getLong("durationMs"),
                            watched = o.optBoolean("watched", false),
                            updatedAtMs = o.getLong("updatedAtMs"),
                            updatedByDeviceId = o.getString("updatedByDeviceId")
                        )
                    )
                }
                val merged = db.mergeProgressLww(incoming)
                val outArr = JSONArray()
                merged.forEach { p ->
                    outArr.put(JSONObject().apply {
                        put("canonicalKey", p.canonicalKey)
                        put("positionMs", p.positionMs)
                        put("durationMs", p.durationMs)
                        put("watched", p.watched)
                        put("updatedAtMs", p.updatedAtMs)
                        put("updatedByDeviceId", p.updatedByDeviceId)
                    })
                }
                json(Response.Status.OK, outArr)
            }

            else -> err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "Endpoint not found")
        }
    }
}
