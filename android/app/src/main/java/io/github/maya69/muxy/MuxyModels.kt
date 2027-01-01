package io.github.maya69.muxy

object MuxyDefaults {
    const val DEFAULT_PORT = 47820
    const val PROTOCOL_VERSION = 1
    const val DEFAULT_DOWNLOAD_FOLDER = "Downloads/muxy"
    const val PEER_ONLINE_TTL_MS = 18_000L

    fun isPeerFresh(lastSeenMs: Long, nowMs: Long = System.currentTimeMillis()): Boolean =
        lastSeenMs > 0L && (nowMs - lastSeenMs) <= PEER_ONLINE_TTL_MS

    val VIDEO_EXTENSIONS = setOf(
        "mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "flv", "wmv"
    )
}

enum class FolderCategory(val wire: String, val label: String) {
    MOVIES("movies", "Movies"),
    SERIES("series", "Series"),
    ANIME("anime", "Anime"),
    PERSONAL("personal", "Personal");

    companion object {
        fun fromWire(value: String): FolderCategory =
            entries.firstOrNull { it.wire.equals(value, ignoreCase = true) } ?: PERSONAL
    }
}

data class SharedFolder(
    val id: String,
    val label: String,
    val path: String,
    val category: FolderCategory,
    val itemCount: Int = 0
)

data class MediaItem(
    val id: String,
    val canonicalKey: String,
    val folderId: String,
    val relativePath: String,
    val title: String,
    val category: FolderCategory,
    val sizeBytes: Long,
    val mtimeMs: Long,
    val fastHash: String,
    val container: String?,
    val updatedAtMs: Long,
    val year: Int? = null,
    val season: Int? = null,
    val episode: Int? = null,
    val tmdbId: Long? = null,
    val anilistId: Long? = null,
    val rating: Double? = null,
    val overview: String? = null,
    val genres: List<String> = emptyList(),
    val posterUrl: String? = null,
    val backdropUrl: String? = null,
    val thumbnailUrl: String? = null,
    val matchSource: String? = null
)

data class WatchProgress(
    val canonicalKey: String,
    val positionMs: Long,
    val durationMs: Long,
    val watched: Boolean,
    val updatedAtMs: Long,
    val updatedByDeviceId: String
)

data class CatalogEntry(
    val item: MediaItem,
    val deviceId: String,
    val deviceName: String,
    val devicePlatform: String,
    val online: Boolean,
    val lastSeenMs: Long,
    val isLocal: Boolean,
    val progress: WatchProgress? = null
)

data class PeerDevice(
    val id: String,
    val name: String,
    val platform: String,
    val addresses: List<String>,
    val authToken: String,
    val online: Boolean,
    val lastSeenMs: Long,
    val catalogCursorMs: Long = 0L,
    val version: String = BuildConfig.VERSION_NAME
)

data class PairingSession(
    val pin: String,
    val expiresAtMs: Long,
    val addresses: List<String>,
    val port: Int,
    val qrPayload: String
)

enum class TransferStatus(val wire: String) {
    QUEUED("queued"),
    RUNNING("running"),
    PAUSED("paused"),
    VERIFYING("verifying"),
    COMPLETED("completed"),
    FAILED("failed"),
    CANCELLED("cancelled");

    companion object {
        fun fromWire(value: String): TransferStatus =
            entries.firstOrNull { it.wire.equals(value, ignoreCase = true) } ?: QUEUED
    }
}

data class TransferJob(
    val id: String,
    val itemId: String,
    val canonicalKey: String,
    val peerId: String,
    val peerName: String,
    val fileName: String,
    val title: String,
    val category: FolderCategory,
    val destPath: String,
    val partPath: String,
    val totalBytes: Long,
    val chunkSize: Int,
    val totalChunks: Int,
    val completedChunks: Int,
    val downloadedBytes: Long,
    val speedBps: Long,
    val etaSeconds: Long?,
    val status: TransferStatus,
    val error: String?,
    val createdAtMs: Long,
    val updatedAtMs: Long,
    val concurrency: Int,
    val direction: String = "download"
)

object MuxyTitleCleaner {
    fun clean(fileName: String): String {
        val stem = fileName.substringBeforeLast('.')
        var s = stem.replace('.', ' ').replace('_', ' ')
        while (s.trimStart().startsWith('[')) {
            val end = s.indexOf(']')
            if (end == -1) break
            s = s.substring(end + 1)
        }
        val cleaned = s.trim().replace(Regex("\\s+"), " ")
        return cleaned.ifEmpty { stem }
    }

    fun formatBytes(bytes: Long): String {
        if (bytes <= 0) return "0 B"
        val units = arrayOf("B", "KB", "MB", "GB", "TB")
        var idx = 0
        var v = bytes.toDouble()
        while (v >= 1024.0 && idx < units.lastIndex) {
            v /= 1024.0
            idx++
        }
        return if (v >= 100 || idx == 0) "${v.toInt()} ${units[idx]}" else String.format("%.1f %s", v, units[idx])
    }
}
