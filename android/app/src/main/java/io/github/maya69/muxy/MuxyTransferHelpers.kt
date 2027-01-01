package io.github.maya69.muxy

import org.json.JSONArray
import org.json.JSONObject

data class TransferChunkPlan(
    val index: Int,
    val offset: Long,
    val length: Long,
    val blake3: String? = null
)

data class TransferManifestInfo(
    val itemId: String,
    val fileName: String,
    val totalBytes: Long,
    val chunkSize: Int,
    val fastHash: String,
    val chunks: List<TransferChunkPlan>
)

object MuxyTransferHelpers {
    const val DEFAULT_CHUNK_SIZE = 4 * 1024 * 1024
    const val MIN_CHUNK_SIZE = 64 * 1024
    const val MAX_CHUNK_SIZE = 16 * 1024 * 1024

    fun clampChunkSize(requested: Int?): Int =
        (requested ?: DEFAULT_CHUNK_SIZE).coerceIn(MIN_CHUNK_SIZE, MAX_CHUNK_SIZE)

    fun adaptiveConcurrency(address: String): Int {
        val host = address.trim()
            .removePrefix("http://")
            .removePrefix("https://")
            .substringBefore('/')
            .substringBefore(':')
        val isLan = host.startsWith("192.168.") ||
            host.startsWith("10.") ||
            host.startsWith("127.") ||
            host == "localhost" ||
            isRfc1918172(host)
        return if (isLan) 2 else 6
    }

    private fun isRfc1918172(host: String): Boolean {
        val parts = host.split('.')
        if (parts.size < 2 || parts[0] != "172") return false
        val second = parts[1].toIntOrNull() ?: return false
        return second in 16..31
    }

    fun sanitizeFileName(raw: String): String {
        val base = raw.replace('\\', '/').substringAfterLast('/').trim()
        val cleaned = buildString {
            for (c in base) {
                if (c in "<>:\"/\\|?*" || c.code < 32) append('_') else append(c)
            }
        }.trim(' ', '.')
        return cleaned.ifEmpty { "download.bin" }
    }

    fun planChunks(totalBytes: Long, chunkSize: Int): List<TransferChunkPlan> {
        if (totalBytes <= 0L) return emptyList()
        val cs = chunkSize.coerceAtLeast(1).toLong()
        val out = mutableListOf<TransferChunkPlan>()
        var offset = 0L
        var index = 0
        while (offset < totalBytes) {
            val len = minOf(cs, totalBytes - offset)
            out.add(TransferChunkPlan(index = index, offset = offset, length = len))
            offset += len
            index++
        }
        return out
    }

    fun manifestToJson(
        itemId: String,
        fileName: String,
        totalBytes: Long,
        chunkSize: Int,
        fastHash: String,
        chunks: List<TransferChunkPlan>
    ): JSONObject {
        val arr = JSONArray()
        chunks.forEach { ch ->
            arr.put(JSONObject().apply {
                put("index", ch.index)
                put("offset", ch.offset)
                put("length", ch.length)
                if (ch.blake3 != null) put("blake3", ch.blake3)
            })
        }
        return JSONObject().apply {
            put("itemId", itemId)
            put("fileName", sanitizeFileName(fileName))
            put("totalBytes", totalBytes)
            put("chunkSize", chunkSize)
            put("fastHash", fastHash)
            put("chunks", arr)
        }
    }

    fun parseManifest(raw: String): TransferManifestInfo {
        val o = JSONObject(raw)
        val arr = o.optJSONArray("chunks") ?: JSONArray()
        val chunks = (0 until arr.length()).map { i ->
            val c = arr.getJSONObject(i)
            TransferChunkPlan(
                index = c.getInt("index"),
                offset = c.getLong("offset"),
                length = c.getLong("length"),
                blake3 = if (c.has("blake3") && !c.isNull("blake3")) c.getString("blake3") else null
            )
        }
        return TransferManifestInfo(
            itemId = o.getString("itemId"),
            fileName = sanitizeFileName(o.getString("fileName")),
            totalBytes = o.getLong("totalBytes"),
            chunkSize = o.getInt("chunkSize"),
            fastHash = o.optString("fastHash", ""),
            chunks = chunks
        )
    }

    fun formatSpeed(bps: Long): String {
        if (bps <= 0L) return "0 B/s"
        return "${MuxyTitleCleaner.formatBytes(bps)}/s"
    }

    fun formatEta(seconds: Long?): String {
        if (seconds == null || seconds <= 0L) return "Done"
        val h = seconds / 3600
        val m = (seconds % 3600) / 60
        val s = seconds % 60
        return when {
            h > 0 -> "${h}h ${m}m"
            m > 0 -> "${m}m ${s}s"
            else -> "${s}s"
        }
    }
}
