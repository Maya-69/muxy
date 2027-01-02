package io.github.maya69.muxy

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

object MuxyMetadataEnricher {

    private val NOISE_REGEX = Regex(
        "\\b(480p|720p|1080p|1440p|2160p|4k|bluray|bdrip|web-dl|webrip|hevc|x264|x265|h264|h265|opus|flac|aac|ddp|dual-audio|multi-audio|10bit|8bit|remux|proper|repack|subbed|dubbed|bd-box)\\b.*",
        RegexOption.IGNORE_CASE
    )
    private val SE_REGEX = Regex("\\bS(\\d{1,2})E(\\d{1,3})\\b", RegexOption.IGNORE_CASE)
    private val SEASON_ONLY_REGEX = Regex("\\b(?:S(\\d{1,2})|Season\\s+(\\d{1,2}))\\b", RegexOption.IGNORE_CASE)
    private val EP_WORD_REGEX = Regex("\\b(?:ep|episode)\\s*\\.?\\s*(\\d{1,4})\\b", RegexOption.IGNORE_CASE)
    private val DASH_EP_REGEX = Regex("\\s-\\s(\\d{1,4})(?:v\\d+)?(?:\\s|\\(|\\[|\\.|$)")
    private val YEAR_REGEX = Regex("\\b(19\\d{2}|20[0-3]\\d)\\b")

    fun cleanSearchTitle(fileName: String): String {
        var s = fileName.substringBeforeLast('.')
        s = s.replace(Regex("^(\\[[^]]+]\\s*)+"), "")
        s = s.replace(Regex("\\[[^]]*]"), " ")
        s = s.replace(Regex("\\([^)]*\\)"), " ")
        s = s.replace('.', ' ').replace('_', ' ')
        s = s.replace(SE_REGEX, "")
        s = s.replace(SEASON_ONLY_REGEX, "")
        s = s.replace(NOISE_REGEX, "")
        s = s.replace(Regex("\\s+-\\s*(?:ep|episode)?\\s*\\d+.*$", RegexOption.IGNORE_CASE), "")
        return s.replace(Regex("\\s+"), " ").trim().ifEmpty { MuxyTitleCleaner.clean(fileName) }
    }

    private fun extractLocalFrameThumb(context: Context, db: MuxyDb, itemId: String): String? {
        val pair = db.findLocalItemWithFolder(itemId) ?: return null
        val dir = File(context.cacheDir, "thumbs").apply { mkdirs() }
        val outFile = File(dir, "$itemId.jpg")
        if (outFile.isFile && outFile.length() > 256L) {
            return Uri.fromFile(outFile).toString()
        }
        var doc = DocumentFile.fromTreeUri(context, Uri.parse(pair.second.path)) ?: return null
        for (part in pair.first.relativePath.replace('\\', '/').split('/').filter { it.isNotEmpty() }) {
            doc = doc.findFile(part) ?: return null
        }
        val uri = doc.uri
        val retriever = MediaMetadataRetriever()
        return try {
            retriever.setDataSource(context, uri)
            val durMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L
            // Avoid black intro frame: pick ~12% into the video (clamped 3s..90s)
            val targetUs = if (durMs > 10_000L) {
                ((durMs * 0.12).toLong().coerceIn(3_000L, 90_000L)) * 1000L
            } else {
                1_000_000L
            }
            val bmp = retriever.getFrameAtTime(targetUs, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                ?: retriever.getFrameAtTime(0L)
                ?: return null
            val scaled = if (bmp.width > 640) {
                val h = (bmp.height * (640f / bmp.width)).toInt().coerceAtLeast(1)
                Bitmap.createScaledBitmap(bmp, 640, h, true)
            } else bmp
            FileOutputStream(outFile).use { fos ->
                scaled.compress(Bitmap.CompressFormat.JPEG, 82, fos)
            }
            Uri.fromFile(outFile).toString()
        } catch (_: Exception) {
            null
        } finally {
            try {
                retriever.release()
            } catch (_: Exception) {
            }
        }
    }

    private fun queryAniList(query: String): JSONObject? {
        return try {
            val payload = JSONObject().apply {
                put(
                    "query",
                    "query (\$s: String) { Page(page:1, perPage:1) { media(search:\$s, type:ANIME, sort:SEARCH_MATCH) { id title { english romaji } description(asHtml:false) seasonYear averageScore genres coverImage { extraLarge large } bannerImage } } }"
                )
                put("variables", JSONObject().put("s", query))
            }.toString()
            val conn = (URL("https://graphql.anilist.co").openConnection() as HttpURLConnection).apply {
                requestMethod = "POST"
                connectTimeout = 8000
                readTimeout = 8000
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
                outputStream.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            }
            val code = conn.responseCode
            val text = (if (code in 200..299) conn.inputStream else conn.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
            conn.disconnect()
            if (code !in 200..299) return null
            JSONObject(text).optJSONObject("data")?.optJSONObject("Page")?.optJSONArray("media")?.optJSONObject(0)
        } catch (_: Exception) {
            null
        }
    }

    private fun queryTmdb(apiKey: String, query: String, isTv: Boolean): JSONObject? {
        return try {
            val endpoint = if (isTv) "tv" else "movie"
            val encoded = URLEncoder.encode(query, "UTF-8")
            val conn = (URL("https://api.themoviedb.org/3/search/$endpoint?api_key=$apiKey&query=$encoded").openConnection() as HttpURLConnection).apply {
                connectTimeout = 8000
                readTimeout = 8000
            }
            val code = conn.responseCode
            val text = (if (code in 200..299) conn.inputStream else conn.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
            conn.disconnect()
            if (code !in 200..299) return null
            JSONObject(text).optJSONArray("results")?.optJSONObject(0)
        } catch (_: Exception) {
            null
        }
    }

    fun enrichCatalog(context: Context, db: MuxyDb): Int {
        val tmdbKey = db.getMeta("tmdb_api_key")?.takeIf { it.isNotBlank() }
        val anilistCache = HashMap<String, JSONObject?>()
        var updated = 0
        for (entry in db.mergedCatalog()) {
            val item = entry.item
            if (!item.posterUrl.isNullOrBlank() || !item.thumbnailUrl.isNullOrBlank()) continue
            val fileName = item.relativePath.substringAfterLast('/')
            val query = cleanSearchTitle(fileName)
            val seMatch = SE_REGEX.find(fileName)
            val seasonMatch = SEASON_ONLY_REGEX.find(fileName)
            val season = seMatch?.groupValues?.get(1)?.toIntOrNull()
                ?: seasonMatch?.groupValues?.get(1)?.toIntOrNull()
                ?: seasonMatch?.groupValues?.get(2)?.toIntOrNull()
            val episode = seMatch?.groupValues?.get(2)?.toIntOrNull()
                ?: EP_WORD_REGEX.find(fileName)?.groupValues?.get(1)?.toIntOrNull()
                ?: DASH_EP_REGEX.find(fileName)?.groupValues?.get(1)?.toIntOrNull()
            val yearHint = YEAR_REGEX.find(fileName)?.groupValues?.get(1)?.toIntOrNull()

            val cacheKey = "${query.lowercase()}::${season ?: 0}"
            fun cachedAniList(): JSONObject? {
                if (anilistCache.containsKey(cacheKey)) return anilistCache[cacheKey]
                val res = (if (season != null && season >= 2) queryAniList("$query Season $season") else null)
                    ?: queryAniList(query)
                anilistCache[cacheKey] = res
                return res
            }

            var matched = false
            if (item.category == FolderCategory.ANIME) {
                cachedAniList()?.let { m ->
                    val genresArr = m.optJSONArray("genres")
                    val genres = if (genresArr != null) (0 until genresArr.length()).map { genresArr.getString(it) } else emptyList()
                    val cover = m.optJSONObject("coverImage")
                    val poster = cover?.optString("extraLarge")?.ifBlank { null } ?: cover?.optString("large")?.ifBlank { null }
                    val banner = m.optString("bannerImage").ifBlank { null } ?: poster
                    val desc = m.optString("description").replace(Regex("<[^>]+>"), " ").replace(Regex("\\s+"), " ").trim().ifBlank { null }
                    db.upsertItemMetadata(
                        itemId = item.id,
                        year = if (m.has("seasonYear") && !m.isNull("seasonYear")) m.optInt("seasonYear") else yearHint,
                        season = season,
                        episode = episode,
                        tmdbId = null,
                        anilistId = m.optLong("id").takeIf { it > 0L },
                        rating = if (m.has("averageScore") && !m.isNull("averageScore")) m.optDouble("averageScore") / 10.0 else null,
                        overview = desc,
                        genres = genres,
                        posterUrl = poster,
                        backdropUrl = banner,
                        thumbUrl = null,
                        matchSource = "anilist"
                    )
                    updated++
                    matched = true
                }
            } else if (item.category == FolderCategory.MOVIES || item.category == FolderCategory.SERIES) {
                val isTv = item.category == FolderCategory.SERIES
                if (tmdbKey != null) {
                    queryTmdb(tmdbKey, query, isTv)?.let { r ->
                        val dateStr = r.optString(if (isTv) "first_air_date" else "release_date", "")
                        val year = dateStr.take(4).toIntOrNull() ?: yearHint
                        val poster = r.optString("poster_path").takeIf { it.isNotBlank() && it != "null" }?.let { "https://image.tmdb.org/t/p/w500$it" }
                        val backdrop = r.optString("backdrop_path").takeIf { it.isNotBlank() && it != "null" }?.let { "https://image.tmdb.org/t/p/w1280$it" }
                        db.upsertItemMetadata(
                            itemId = item.id,
                            year = year,
                            season = season,
                            episode = episode,
                            tmdbId = r.optLong("id").takeIf { it > 0L },
                            anilistId = null,
                            rating = r.optDouble("vote_average", 0.0).takeIf { it > 0.0 },
                            overview = r.optString("overview").ifBlank { null },
                            genres = emptyList(),
                            posterUrl = poster,
                            backdropUrl = backdrop,
                            thumbUrl = null,
                            matchSource = "tmdb"
                        )
                        updated++
                        matched = true
                    }
                }
                if (!matched) {
                    cachedAniList()?.let { m ->
                        val genresArr = m.optJSONArray("genres")
                        val genres = if (genresArr != null) (0 until genresArr.length()).map { genresArr.getString(it) } else emptyList()
                        val cover = m.optJSONObject("coverImage")
                        val poster = cover?.optString("extraLarge")?.ifBlank { null } ?: cover?.optString("large")?.ifBlank { null }
                        val banner = m.optString("bannerImage").ifBlank { null } ?: poster
                        db.upsertItemMetadata(
                            itemId = item.id,
                            year = if (m.has("seasonYear") && !m.isNull("seasonYear")) m.optInt("seasonYear") else yearHint,
                            season = season,
                            episode = episode,
                            tmdbId = null,
                            anilistId = m.optLong("id").takeIf { it > 0L },
                            rating = if (m.has("averageScore") && !m.isNull("averageScore")) m.optDouble("averageScore") / 10.0 else null,
                            overview = m.optString("description").replace(Regex("<[^>]+>"), " ").replace(Regex("\\s+"), " ").trim().ifBlank { null },
                            genres = genres,
                            posterUrl = poster,
                            backdropUrl = banner,
                            thumbUrl = null,
                            matchSource = "anilist"
                        )
                        updated++
                        matched = true
                    }
                }
            }

            if (!matched && entry.isLocal) {
                extractLocalFrameThumb(context, db, item.id)?.let { localUri ->
                    db.upsertItemMetadata(
                        itemId = item.id,
                        year = yearHint,
                        season = season,
                        episode = episode,
                        tmdbId = null,
                        anilistId = null,
                        rating = null,
                        overview = null,
                        genres = emptyList(),
                        posterUrl = null,
                        backdropUrl = null,
                        thumbUrl = localUri,
                        matchSource = "local"
                    )
                    updated++
                }
            }
        }
        return updated
    }
}
