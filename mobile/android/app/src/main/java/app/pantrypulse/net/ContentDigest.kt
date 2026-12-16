package app.pantrypulse.net

import java.security.MessageDigest
import java.util.Base64

/** The `Content-Digest` header (RFC 9530), so the server can detect a damaged upload. */
object ContentDigest {
    const val HEADER = "Content-Digest"

    fun of(body: ByteArray): String {
        val hash = MessageDigest.getInstance("SHA-256").digest(body)
        return "sha-256=:${Base64.getEncoder().encodeToString(hash)}:"
    }
}
