package app.pantrypulse.net

import org.junit.Assert.assertEquals
import org.junit.Test

class ContentDigestTest {
    @Test
    fun `matches the example in RFC 9530`() {
        assertEquals(
            "sha-256=:RK/0qy18MlBSVnWgjwz6lZEWjP/lF5HF9bvEF8FabDg=:",
            ContentDigest.of("{\"hello\": \"world\"}\n".toByteArray())
        )
    }
}
