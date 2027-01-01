package io.github.maya69.muxy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MuxyPhase2Test {
    @Test
    fun parsesByteRangesAccurately() {
        assertEquals(ByteRange(0, 99), MuxyStreamHelpers.parseByteRange("bytes=0-99", 1000))
        assertEquals(ByteRange(500, 999), MuxyStreamHelpers.parseByteRange("bytes=500-", 1000))
        assertEquals(ByteRange(900, 999), MuxyStreamHelpers.parseByteRange("bytes=-100", 1000))
        assertEquals(ByteRange(950, 999), MuxyStreamHelpers.parseByteRange("bytes=950-5000", 1000))
        assertNull(MuxyStreamHelpers.parseByteRange("bytes=1000-", 1000))
        assertNull(MuxyStreamHelpers.parseByteRange("bytes=50-10", 1000))
        assertNull(MuxyStreamHelpers.parseByteRange("items=0-5", 1000))
    }

    @Test
    fun marksWatchedAtNinetyPercent() {
        assertFalse(MuxyStreamHelpers.isWatched(899, 1000))
        assertTrue(MuxyStreamHelpers.isWatched(900, 1000))
        assertTrue(MuxyStreamHelpers.isWatched(1000, 1000))
    }

    @Test
    fun resolvesLwwProgressDeterministically() {
        val a = WatchProgress("hash:x", 100, 1000, false, 1000L, "dev-a")
        val b = WatchProgress("hash:x", 200, 1000, false, 2000L, "dev-a")
        val tie = WatchProgress("hash:x", 300, 1000, false, 2000L, "dev-b")
        assertTrue(MuxyStreamHelpers.lwwWins(b, a))
        assertFalse(MuxyStreamHelpers.lwwWins(a, b))
        assertTrue(MuxyStreamHelpers.lwwWins(tie, b))
        assertFalse(MuxyStreamHelpers.lwwWins(b, tie))
    }

    @Test
    fun formatsDurationsCleanly() {
        assertEquals("0:45", MuxyStreamHelpers.formatDuration(45_000))
        assertEquals("12:34", MuxyStreamHelpers.formatDuration(754_000))
        assertEquals("1:02:03", MuxyStreamHelpers.formatDuration(3_723_000))
    }

    @Test
    fun parsesValidMuxyQrPayload() {
        val raw = """{"app":"muxy","v":1,"deviceName":"Desktop Peer","pin":"668488","port":47820,"addresses":["100.64.0.1:47820","192.168.1.50"]}"""
        val res = MuxyPeerClient.parseQrPayload(raw)
        assertTrue(res.isSuccess)
        val qr = res.getOrThrow()
        assertEquals("668488", qr.pin)
        assertEquals("Desktop Peer", qr.deviceName)
        assertEquals(listOf("100.64.0.1:47820", "192.168.1.50:47820"), qr.addresses)

        assertTrue(MuxyPeerClient.parseQrPayload("""{"app":"other","pin":"123456"}""").isFailure)
        assertTrue(MuxyPeerClient.parseQrPayload("""{"app":"muxy","pin":"12","addresses":["100.1.1.1"]}""").isFailure)
    }
}
