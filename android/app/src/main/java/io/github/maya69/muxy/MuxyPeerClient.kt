package io.github.maya69.muxy

import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.URL

object MuxyPeerClient {

    fun localAddresses(port: Int = MuxyDefaults.DEFAULT_PORT): List<String> {
        val tailscale = mutableListOf<String>()
        val lan = mutableListOf<String>()
        try {
            NetworkInterface.getNetworkInterfaces()?.toList()?.forEach { nif ->
                nif.inetAddresses.toList().forEach { addr ->
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        val ip = addr.hostAddress ?: return@forEach
                        if (ip.startsWith("100.")) tailscale.add("$ip:$port")
                        else lan.add("$ip:$port")
                    }
                }
            }
        } catch (_: Exception) {
        }
        return tailscale + lan
    }

    fun normalizeBaseUrl(raw: String): String {
        val trimmed = raw.trim().trimEnd('/')
        return when {
            trimmed.startsWith("http://") || trimmed.startsWith("https://") -> trimmed
            trimmed.contains(':') -> "http://$trimmed"
            else -> "http://$trimmed:${MuxyDefaults.DEFAULT_PORT}"
        }
    }

    fun fetchPeerFolders(peer: PeerDevice): Result<List<SharedFolder>> = runCatching {
        val addr = peer.addresses.firstOrNull() ?: error("No address for ${peer.name}")
        val base = normalizeBaseUrl(addr)
        val (code, text) = request("$base/api/v1/folders", "GET", peer.authToken)
        if (code !in 200..299) error("Peer returned HTTP $code")
        val arr = JSONArray(text)
        (0 until arr.length()).map { i ->
            val o = arr.getJSONObject(i)
            SharedFolder(
                id = o.optString("id"),
                label = o.optString("label", "Folder"),
                path = o.optString("path", ""),
                category = FolderCategory.fromWire(o.optString("category", "movies")),
                itemCount = o.optInt("itemCount", 0)
            )
        }
    }

    private fun request(
        url: String,
        method: String = "GET",
        bearer: String? = null,
        bodyJson: String? = null
    ): Pair<Int, String> {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = 4000
            readTimeout = 4000
            setRequestProperty("Accept", "application/json")
            if (bearer != null) setRequestProperty("Authorization", "Bearer $bearer")
            if (bodyJson != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
                outputStream.use { it.write(bodyJson.toByteArray(Charsets.UTF_8)) }
            }
        }
        val code = conn.responseCode
        val stream = if (code in 200..299) conn.inputStream else conn.errorStream
        val text = stream?.bufferedReader()?.use { it.readText() } ?: ""
        conn.disconnect()
        return code to text
    }

    fun pairWithRemote(db: MuxyDb, address: String, pin: String): Result<PeerDevice> = runCatching {
        val base = normalizeBaseUrl(address)
        val payload = JSONObject().apply {
            put("pin", pin.trim())
            put("peerDeviceId", db.deviceId())
            put("peerDeviceName", db.deviceName())
            put("peerPlatform", "android")
            put("peerAddresses", JSONArray(localAddresses()))
            put("peerPort", MuxyDefaults.DEFAULT_PORT)
            put("peerVersion", BuildConfig.VERSION_NAME)
        }.toString()

        val (code, text) = request("$base/api/v1/pair/challenge", "POST", bodyJson = payload)
        if (code !in 200..299) {
            error("Pairing failed ($code): $text")
        }
        val json = JSONObject(text)
        val dev = json.getJSONObject("device")
        val token = json.getString("token")
        val addrsJson = dev.optJSONArray("addresses") ?: JSONArray()
        val addrs = mutableListOf<String>()
        val hostPort = base.removePrefix("http://").removePrefix("https://")
        addrs.add(hostPort)
        for (i in 0 until addrsJson.length()) {
            val a = addrsJson.getString(i)
            if (!addrs.contains(a)) addrs.add(a)
        }
        val peer = PeerDevice(
            id = dev.getString("id"),
            name = dev.getString("name"),
            platform = dev.optString("platform", "linux"),
            addresses = addrs,
            authToken = token,
            online = true,
            lastSeenMs = System.currentTimeMillis(),
            version = dev.optString("version", BuildConfig.VERSION_NAME)
        )
        db.upsertPeer(peer)
        syncPeer(db, peer)
        peer
    }

    fun syncPeer(db: MuxyDb, peer: PeerDevice): Boolean {
        val hb = JSONObject().apply {
            put("deviceId", db.deviceId())
            put("sentAtMs", System.currentTimeMillis())
            put("catalogUpdatedAtMs", db.localCatalogUpdatedAt())
        }.toString()

        for (addr in peer.addresses) {
            try {
                val base = normalizeBaseUrl(addr)
                val (hbCode, _) = request("$base/api/v1/heartbeat", "POST", peer.authToken, hb)
                if (hbCode in 200..299) {
                    db.setPeerStatus(peer.id, true, System.currentTimeMillis())
                    val (catCode, catText) = request(
                        "$base/api/v1/catalog?since=${peer.catalogCursorMs}",
                        "GET",
                        peer.authToken
                    )
                    if (catCode in 200..299) {
                        val delta = JSONObject(catText)
                        val cursor = delta.optLong("cursorMs", peer.catalogCursorMs)
                        val itemsArr = delta.optJSONArray("items") ?: JSONArray()
                        val items = mutableListOf<MediaItem>()
                        for (i in 0 until itemsArr.length()) {
                            val o = itemsArr.getJSONObject(i)
                            items.add(parseMediaItemJson(o, peer.addresses, peer.authToken))
                        }
                        val delArr = delta.optJSONArray("deletedIds") ?: JSONArray()
                        val deleted = (0 until delArr.length()).map { delArr.getString(it) }
                        if (items.isNotEmpty() || deleted.isNotEmpty()) {
                            db.upsertItems(peer.id, items, deleted)
                        }
                        if (cursor > peer.catalogCursorMs) {
                            db.setPeerCursor(peer.id, cursor)
                        }
                    }
                    // Sync shared TMDB API key from paired peer if missing locally
                    try {
                        if (db.getMeta("tmdb_api_key").isNullOrBlank()) {
                            val (kCode, kText) = request("$base/api/v1/config/tmdb-key", "GET", peer.authToken)
                            if (kCode in 200..299) {
                                val k = JSONObject(kText).optString("tmdbApiKey", "").trim()
                                if (k.isNotEmpty() && k != "null" && k != "your_tmdb_api_key_here") {
                                    db.setMeta("tmdb_api_key", k)
                                }
                            }
                        }
                    } catch (_: Exception) {
                    }
                    // Reuse peer-cached posters/backdrops/metadata keyed by canonicalKey
                    try {
                        val (mCode, mText) = request("$base/api/v1/metadata/shared", "GET", peer.authToken)
                        if (mCode in 200..299) {
                            db.applySharedMetadata(JSONArray(mText), peer.addresses, peer.authToken)
                        }
                    } catch (_: Exception) {
                    }
                    // Sync watch progress via LWW
                    try {
                        val progArr = JSONArray()
                        db.allProgress().forEach { p ->
                            progArr.put(JSONObject().apply {
                                put("canonicalKey", p.canonicalKey)
                                put("positionMs", p.positionMs)
                                put("durationMs", p.durationMs)
                                put("watched", p.watched)
                                put("updatedAtMs", p.updatedAtMs)
                                put("updatedByDeviceId", p.updatedByDeviceId)
                            })
                        }
                        val (pCode, pText) = request("$base/api/v1/progress/sync", "POST", peer.authToken, progArr.toString())
                        if (pCode in 200..299) {
                            val mergedArr = JSONArray(pText)
                            val merged = (0 until mergedArr.length()).map { idx ->
                                val o = mergedArr.getJSONObject(idx)
                                WatchProgress(
                                    canonicalKey = o.getString("canonicalKey"),
                                    positionMs = o.getLong("positionMs"),
                                    durationMs = o.getLong("durationMs"),
                                    watched = o.optBoolean("watched", false),
                                    updatedAtMs = o.getLong("updatedAtMs"),
                                    updatedByDeviceId = o.getString("updatedByDeviceId")
                                )
                            }
                            db.mergeProgressLww(merged)
                        }
                    } catch (_: Exception) {
                    }
                    return true
                }
            } catch (_: Exception) {
            }
        }
        db.markPeerOfflineIfStale(peer.id)
        return false
    }

    fun parseMediaItemJson(o: JSONObject, peerAddresses: List<String>, authToken: String): MediaItem {
        val genresArr = o.optJSONArray("genres")
        val genres = if (genresArr != null) {
            (0 until genresArr.length()).map { genresArr.getString(it) }
        } else {
            emptyList()
        }
        fun optStr(k: String): String? = if (o.has(k) && !o.isNull(k)) o.optString(k).takeIf { it.isNotBlank() } else null
        return MediaItem(
            id = o.getString("id"),
            canonicalKey = o.getString("canonicalKey"),
            folderId = o.getString("folderId"),
            relativePath = o.getString("relativePath"),
            title = o.getString("title"),
            category = FolderCategory.fromWire(o.optString("category", "personal")),
            sizeBytes = o.getLong("sizeBytes"),
            mtimeMs = o.getLong("mtimeMs"),
            fastHash = o.getString("fastHash"),
            container = optStr("container"),
            updatedAtMs = o.getLong("updatedAtMs"),
            year = if (o.has("year") && !o.isNull("year")) o.optInt("year") else null,
            season = if (o.has("season") && !o.isNull("season")) o.optInt("season") else null,
            episode = if (o.has("episode") && !o.isNull("episode")) o.optInt("episode") else null,
            tmdbId = if (o.has("tmdbId") && !o.isNull("tmdbId")) o.optLong("tmdbId") else null,
            anilistId = if (o.has("anilistId") && !o.isNull("anilistId")) o.optLong("anilistId") else null,
            rating = if (o.has("rating") && !o.isNull("rating")) o.optDouble("rating") else null,
            overview = optStr("overview"),
            genres = genres,
            posterUrl = MuxyMetadataHelpers.resolveArtworkUrl(optStr("posterUrl"), peerAddresses, authToken),
            backdropUrl = MuxyMetadataHelpers.resolveArtworkUrl(optStr("backdropUrl"), peerAddresses, authToken),
            thumbnailUrl = MuxyMetadataHelpers.resolveArtworkUrl(optStr("thumbnailUrl"), peerAddresses, authToken),
            matchSource = optStr("matchSource")
        )
    }

    fun syncAllPeers(db: MuxyDb) {
        db.listPeers().forEach { syncPeer(db, it) }
    }

    data class ScannedQr(val pin: String, val addresses: List<String>, val deviceName: String)

    fun parseQrPayload(raw: String): Result<ScannedQr> = runCatching {
        val json = JSONObject(raw.trim())
        if (json.optString("app") != "muxy") {
            error("Not a Muxy pairing QR code.")
        }
        val pin = json.getString("pin").trim()
        if (pin.length != 6 || !pin.all(Char::isDigit)) {
            error("Invalid 6-digit PIN in QR code.")
        }
        val port = json.optInt("port", MuxyDefaults.DEFAULT_PORT)
        val arr = json.optJSONArray("addresses") ?: JSONArray()
        val addrs = (0 until arr.length())
            .map { arr.getString(it).trim() }
            .filter { it.isNotEmpty() }
            .map { if (it.contains(':')) it else "$it:$port" }
        if (addrs.isEmpty()) {
            error("QR code contains no reachable IP addresses.")
        }
        ScannedQr(pin = pin, addresses = addrs, deviceName = json.optString("deviceName", "Muxy Device"))
    }

    fun pairFromQr(db: MuxyDb, qr: ScannedQr): Result<PeerDevice> {
        var lastErr: Throwable? = null
        for (addr in qr.addresses) {
            val res = pairWithRemote(db, addr, qr.pin)
            if (res.isSuccess) return res
            lastErr = res.exceptionOrNull()
        }
        return Result.failure(lastErr ?: IllegalStateException("Could not reach ${qr.deviceName}."))
    }
}
