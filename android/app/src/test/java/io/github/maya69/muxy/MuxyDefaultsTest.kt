package io.github.maya69.muxy

import org.junit.Assert.assertEquals
import org.junit.Test

class MuxyDefaultsTest {
    @Test
    fun defaultsMatchSharedProtocol() {
        assertEquals(47820, MuxyDefaults.DEFAULT_PORT)
        assertEquals(1, MuxyDefaults.PROTOCOL_VERSION)
        assertEquals("Downloads/muxy", MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER)
    }

    @Test
    fun cleansAnimeAndMovieFilenames() {
        assertEquals("Frieren - 01 (1080p)", MuxyTitleCleaner.clean("[SubsPlease] Frieren - 01 (1080p).mkv"))
        assertEquals("Dune Part Two 2024", MuxyTitleCleaner.clean("Dune.Part.Two.2024.mkv"))
    }

    @Test
    fun normalizesPeerUrls() {
        assertEquals("http://100.100.56.1:47820", MuxyPeerClient.normalizeBaseUrl("100.100.56.1"))
        assertEquals("http://100.100.56.1:9000", MuxyPeerClient.normalizeBaseUrl("100.100.56.1:9000"))
        assertEquals("https://muxy.example.com", MuxyPeerClient.normalizeBaseUrl("https://muxy.example.com/"))
    }

    @Test
    fun evaluatesPeerFreshnessWithTtl() {
        val now = 100_000L
        assertEquals(true, MuxyDefaults.isPeerFresh(now - 2_000L, now))
        assertEquals(true, MuxyDefaults.isPeerFresh(now - MuxyDefaults.PEER_ONLINE_TTL_MS, now))
        assertEquals(false, MuxyDefaults.isPeerFresh(now - MuxyDefaults.PEER_ONLINE_TTL_MS - 1L, now))
        assertEquals(false, MuxyDefaults.isPeerFresh(0L, now))
    }
}
