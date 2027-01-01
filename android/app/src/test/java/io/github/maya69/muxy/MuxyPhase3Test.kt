package io.github.maya69.muxy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MuxyPhase3Test {

    @Test
    fun blake3MatchesOfficialVectors() {
        // Official BLAKE3 test vector: ""
        assertEquals(
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
            MuxyBlake3.hashHex(ByteArray(0))
        )
        // Official BLAKE3 test vector: "abc"
        assertEquals(
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
            MuxyBlake3.hashHex("abc".toByteArray(Charsets.UTF_8))
        )
        // Official BLAKE3 multi-chunk vector: bytes 0..250 repeating for 1025 bytes (len = 1025)
        val multi = ByteArray(1025) { (it % 251).toByte() }
        assertEquals(
            "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
            MuxyBlake3.hashHex(multi)
        )
    }

    @Test
    fun plansChunksCoveringEveryByte() {
        val chunks = MuxyTransferHelpers.planChunks(10_000L, 3_000)
        assertEquals(4, chunks.size)
        assertEquals(0L, chunks[0].offset)
        assertEquals(3_000L, chunks[0].length)
        assertEquals(9_000L, chunks[3].offset)
        assertEquals(1_000L, chunks[3].length)
    }

    @Test
    fun adaptiveConcurrencyMatchesSpec() {
        assertEquals(2, MuxyTransferHelpers.adaptiveConcurrency("192.168.1.44:47820"))
        assertEquals(2, MuxyTransferHelpers.adaptiveConcurrency("10.0.0.5:47820"))
        assertEquals(6, MuxyTransferHelpers.adaptiveConcurrency("100.100.56.1:47820"))
        assertEquals(6, MuxyTransferHelpers.adaptiveConcurrency("172.32.0.1:47820"))
    }

    @Test
    fun sanitizesUnsafeFileNames() {
        assertEquals("evil_movie_.mkv", MuxyTransferHelpers.sanitizeFileName("../../evil:movie?.mkv"))
        assertEquals("clip.mp4", MuxyTransferHelpers.sanitizeFileName("sub\\clip.mp4"))
        assertEquals("download.bin", MuxyTransferHelpers.sanitizeFileName("..."))
    }

    @Test
    fun manifestJsonRoundTrips() {
        val chunks = listOf(
            TransferChunkPlan(0, 0L, 100L, "deadbeef"),
            TransferChunkPlan(1, 100L, 50L, null)
        )
        val json = MuxyTransferHelpers.manifestToJson("it-1", "Movie.mkv", 150L, 100, "abc", chunks)
        val parsed = MuxyTransferHelpers.parseManifest(json.toString())
        assertEquals("it-1", parsed.itemId)
        assertEquals("Movie.mkv", parsed.fileName)
        assertEquals(150L, parsed.totalBytes)
        assertEquals(2, parsed.chunks.size)
        assertEquals("deadbeef", parsed.chunks[0].blake3)
        assertTrue(parsed.chunks[1].blake3 == null)
    }
}
