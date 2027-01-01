package io.github.maya69.muxy

data class ByteRange(val start: Long, val end: Long) {
    val length: Long get() = end - start + 1
}

object MuxyStreamHelpers {
    fun contentTypeForExt(ext: String?): String = when (ext?.lowercase()) {
        "mp4", "m4v" -> "video/mp4"
        "mkv" -> "video/x-matroska"
        "webm" -> "video/webm"
        "mov" -> "video/quicktime"
        "avi" -> "video/x-msvideo"
        "ts", "m2ts" -> "video/mp2t"
        "flv" -> "video/x-flv"
        "wmv" -> "video/x-ms-wmv"
        else -> "application/octet-stream"
    }

    /**
     * Parses HTTP Range header (`bytes=start-end`, `bytes=start-`, `bytes=-suffix`)
     * into inclusive bounds for a file of `totalLen` bytes. Returns null if invalid.
     */
    fun parseByteRange(header: String?, totalLen: Long): ByteRange? {
        if (header.isNullOrBlank() || totalLen <= 0L) return null
        val trimmed = header.trim()
        if (!trimmed.startsWith("bytes=")) return null
        val first = trimmed.removePrefix("bytes=").substringBefore(',').trim()
        val dash = first.indexOf('-')
        if (dash == -1) return null
        val startStr = first.substring(0, dash).trim()
        val endStr = first.substring(dash + 1).trim()

        return if (startStr.isEmpty()) {
            val suffix = endStr.toLongOrNull() ?: return null
            if (suffix <= 0L) return null
            val start = (totalLen - suffix).coerceAtLeast(0L)
            ByteRange(start, totalLen - 1L)
        } else {
            val start = startStr.toLongOrNull() ?: return null
            if (start < 0L || start >= totalLen) return null
            val end = if (endStr.isEmpty()) {
                totalLen - 1L
            } else {
                (endStr.toLongOrNull() ?: return null).coerceAtMost(totalLen - 1L)
            }
            if (end < start) return null
            ByteRange(start, end)
        }
    }

    fun isWatched(positionMs: Long, durationMs: Long): Boolean =
        durationMs > 0L && positionMs * 10L >= durationMs * 9L

    fun lwwWins(incoming: WatchProgress, current: WatchProgress): Boolean =
        if (incoming.updatedAtMs != current.updatedAtMs) {
            incoming.updatedAtMs > current.updatedAtMs
        } else {
            incoming.updatedByDeviceId > current.updatedByDeviceId
        }

    fun formatDuration(ms: Long): String {
        val totalSec = (ms / 1000L).coerceAtLeast(0L)
        val h = totalSec / 3600L
        val m = (totalSec % 3600L) / 60L
        val s = totalSec % 60L
        return if (h > 0L) "%d:%02d:%02d".format(h, m, s) else "%d:%02d".format(m, s)
    }
}
