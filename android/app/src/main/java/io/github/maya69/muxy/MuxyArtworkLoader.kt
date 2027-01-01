package io.github.maya69.muxy

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

object MuxyMetadataHelpers {
    fun resolveArtworkUrl(rawUrl: String?, peerAddresses: List<String>, authToken: String?): String? {
        val trimmed = rawUrl?.trim().orEmpty()
        if (trimmed.isEmpty()) return null
        if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) return trimmed
        val firstAddr = peerAddresses.firstOrNull()?.trim()?.trimEnd('/') ?: return null
        val base = when {
            firstAddr.startsWith("http://") || firstAddr.startsWith("https://") -> firstAddr
            firstAddr.contains(':') -> "http://$firstAddr"
            else -> "http://$firstAddr:${MuxyDefaults.DEFAULT_PORT}"
        }
        val path = if (trimmed.startsWith("/")) trimmed else "/$trimmed"
        val sep = if (path.contains('?')) '&' else '?'
        return if (!authToken.isNullOrBlank()) "$base$path${sep}token=$authToken" else "$base$path"
    }

    fun formatSubtitle(item: MediaItem): String {
        val parts = mutableListOf<String>()
        item.year?.let { parts.add(it.toString()) }
        if (item.season != null && item.episode != null) {
            parts.add("S%02dE%02d".format(item.season, item.episode))
        } else if (item.episode != null) {
            parts.add("Ep ${item.episode}")
        }
        item.rating?.let { parts.add("★ %.1f".format(it)) }
        if (item.genres.isNotEmpty()) {
            parts.add(item.genres.take(2).joinToString(" · "))
        }
        return parts.joinToString(" · ")
    }

    fun cacheKey(url: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(url.toByteArray(Charsets.UTF_8))
        return digest.take(12).joinToString("") { "%02x".format(it) }
    }
}

object MuxyArtworkLoader {
    private val memoryCache = object : LruCache<String, Bitmap>(24 * 1024 * 1024) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.byteCount
    }

    suspend fun load(context: Context, url: String): Bitmap? = withContext(Dispatchers.IO) {
        val key = MuxyMetadataHelpers.cacheKey(url)
        memoryCache.get(key)?.let { return@withContext it }

        if (url.startsWith("file://")) {
            val localPath = url.removePrefix("file://")
            BitmapFactory.decodeFile(localPath)?.let { bmp ->
                memoryCache.put(key, bmp)
                return@withContext bmp
            }
            return@withContext null
        }

        val dir = File(context.cacheDir, "artwork").apply { mkdirs() }
        val file = File(dir, "$key.img")
        if (file.isFile && file.length() > 128L) {
            BitmapFactory.decodeFile(file.absolutePath)?.let { bmp ->
                memoryCache.put(key, bmp)
                return@withContext bmp
            }
        }

        try {
            val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                connectTimeout = 5000
                readTimeout = 8000
            }
            if (conn.responseCode in 200..299) {
                val bytes = conn.inputStream.use { it.readBytes() }
                conn.disconnect()
                if (bytes.size > 128) {
                    file.writeBytes(bytes)
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.let { bmp ->
                        memoryCache.put(key, bmp)
                        return@withContext bmp
                    }
                }
            } else {
                conn.disconnect()
            }
        } catch (_: Exception) {
        }
        null
    }
}

@Composable
fun MuxyArtworkImage(
    url: String?,
    contentDescription: String,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Crop
) {
    if (url.isNullOrBlank()) return
    val context = LocalContext.current
    var bitmap by remember(url) { mutableStateOf<Bitmap?>(null) }

    LaunchedEffect(url) {
        bitmap = MuxyArtworkLoader.load(context, url)
    }

    bitmap?.let { bmp ->
        Image(
            bitmap = bmp.asImageBitmap(),
            contentDescription = contentDescription,
            contentScale = contentScale,
            modifier = modifier
        )
    }
}
