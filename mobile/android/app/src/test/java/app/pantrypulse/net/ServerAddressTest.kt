package app.pantrypulse.net

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class ServerAddressTest {
    @Test
    fun `bare addresses become https origins`() {
        assertEquals("https://192.168.1.50", ServerAddress.normalize(" 192.168.1.50 "))
        assertEquals("https://pantry.local:8443", ServerAddress.normalize("Pantry.Local:8443"))
        assertEquals("https://pantrypulse.gramzon.no", ServerAddress.normalize("https://pantrypulse.gramzon.no/#/today"))
        assertEquals("https://host.example", ServerAddress.normalize("https://host.example:443/"))
    }

    @Test
    fun `plain http and empty input are rejected`() {
        assertThrows(IllegalArgumentException::class.java) { ServerAddress.normalize("http://192.168.1.50") }
        assertThrows(IllegalArgumentException::class.java) { ServerAddress.normalize("   ") }
    }

    @Test
    fun `same origin requires scheme host and port to match`() {
        val server = ServerConfig("https://192.168.1.50", spkiPin = "pin")
        assertTrue(server.isSameOrigin("https://192.168.1.50/api/health/live"))
        assertTrue(server.isSameOrigin("https://192.168.1.50:443/"))
        assertFalse(server.isSameOrigin("http://192.168.1.50/"))
        assertFalse(server.isSameOrigin("https://192.168.1.50:8443/"))
        assertFalse(server.isSameOrigin("https://192.168.1.51/"))
        assertFalse(server.isSameOrigin("https://192.168.1.50.evil.example/"))
        assertFalse(server.isSameOrigin(null))

        val withPort = ServerConfig("https://pantry.local:8443", spkiPin = null)
        assertTrue(withPort.isSameOrigin("https://PANTRY.local:8443/#/settings"))
        assertFalse(withPort.isSameOrigin("https://pantry.local/"))
    }
}
