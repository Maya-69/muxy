package io.github.maya69.muxy

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MuxyPhase4Test {

    @Test
    fun resolvesRelativePeerArtworkUrlsWithToken() {
        val resolved = MuxyMetadataHelpers.resolveArtworkUrl(
            rawUrl = "/api/v1/artwork/abc?kind=poster",
            peerAddresses = listOf("100.64.0.1:47820"),
            authToken = "tok123"
        )
        assertEquals("http://100.64.0.1:47820/api/v1/artwork/abc?kind=poster&token=tok123", resolved)

        val abs = MuxyMetadataHelpers.resolveArtworkUrl(
            rawUrl = "https://image.example/p.jpg",
            peerAddresses = listOf("100.64.0.1:47820"),
            authToken = "tok123"
        )
        assertEquals("https://image.example/p.jpg", abs)

        assertNull(MuxyMetadataHelpers.resolveArtworkUrl(null, listOf("100.64.0.1:47820"), "tok"))
    }

    @Test
    fun parsesCatalogMetadataJsonAndFormatsSubtitle() {
        val obj = JSONObject().apply {
            put("id", "it-1")
            put("canonicalKey", "hash:xyz")
            put("folderId", "f1")
            put("relativePath", "Frieren/01.mkv")
            put("title", "Frieren: Beyond Journey's End")
            put("category", "anime")
            put("sizeBytes", 123456L)
            put("mtimeMs", 1L)
            put("fastHash", "xyz")
            put("container", "mkv")
            put("updatedAtMs", 99L)
            put("year", 2023)
            put("episode", 1)
            put("anilistId", 154587L)
            put("rating", 9.1)
            put("overview", "After a ten-year quest...")
            put("genres", JSONArray(listOf("Adventure", "Drama", "Fantasy")))
            put("posterUrl", "/api/v1/artwork/it-1?kind=poster")
            put("matchSource", "anilist")
        }

        val item = MuxyPeerClient.parseMediaItemJson(obj, listOf("100.64.0.9:47820"), "t1")
        assertEquals(2023, item.year)
        assertEquals(1, item.episode)
        assertEquals(154587L, item.anilistId)
        assertEquals(listOf("Adventure", "Drama", "Fantasy"), item.genres)
        assertEquals("http://100.64.0.9:47820/api/v1/artwork/it-1?kind=poster&token=t1", item.posterUrl)
        assertEquals("2023 · Ep 1 · ★ 9.1 · Adventure · Drama", MuxyMetadataHelpers.formatSubtitle(item))
    }
}
