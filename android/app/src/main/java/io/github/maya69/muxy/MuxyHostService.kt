package io.github.maya69.muxy

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import fi.iki.elonen.NanoHTTPD
import org.json.JSONArray
import org.json.JSONObject
import java.security.SecureRandom

class MuxyHostService : Service() {

    private var server: EmbeddedMuxyServer? = null
    private lateinit var db: MuxyDb

    override fun onCreate() {
        super.onCreate()
        db = MuxyDb(this)
        ensureNotificationChannel()
        startForeground(NOTIF_ID, buildNotification())
        server = EmbeddedMuxyServer(db, MuxyDefaults.DEFAULT_PORT).also {
            try {
                it.start(NanoHTTPD.SOCKET_READ_TIMEOUT, false)
                isRunning = true
            } catch (_: Exception) {
                isRunning = false
            }
        }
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
        @Volatile
        var isRunning: Boolean = false
    }
}

private class EmbeddedMuxyServer(
    private val db: MuxyDb,
    port: Int
) : NanoHTTPD(port) {

    private val rng = SecureRandom()

    private fun json(status: Response.IStatus, obj: Any): Response =
        newFixedLengthResponse(status, "application/json", obj.toString())

    private fun err(status: Response.IStatus, code: String, message: String): Response =
        json(status, JSONObject().apply {
            put("code", code)
            put("message", message)
        })

    private fun authorized(session: IHTTPSession): PeerDevice? {
        val raw = session.headers["authorization"] ?: return null
        val token = raw.removePrefix("Bearer ").trim()
        if (token.isEmpty()) return null
        return db.findPeerByToken(token)
    }

    private fun mintToken(): String {
        val bytes = ByteArray(32)
        rng.nextBytes(bytes)
        return bytes.joinToString("") { "%02x".format(it) }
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
                    })
                }
                json(Response.Status.OK, JSONObject().apply {
                    put("cursorMs", maxTs)
                    put("items", arr)
                    put("deletedIds", JSONArray(deleted))
                })
            }

            else -> err(Response.Status.NOT_FOUND, "ITEM_NOT_FOUND", "Endpoint not found")
        }
    }
}
