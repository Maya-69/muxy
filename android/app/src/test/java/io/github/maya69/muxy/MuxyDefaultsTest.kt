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
}
