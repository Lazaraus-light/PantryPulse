package app.pantrypulse.net

import android.content.Context
import org.conscrypt.Conscrypt
import java.io.IOException
import java.net.URI
import java.net.URL
import java.security.KeyStore
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.Base64
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLException
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

/**
 * The PantryPulse server this app talks to.
 *
 * [baseUrl] is an origin such as `https://192.168.1.50` or
 * `https://pantrypulse.gramzon.no`. [spkiPin] is set for home servers with a
 * self-signed certificate: the base64 SHA-256 of the certificate's public key,
 * accepted once by the user. Servers with a normally trusted certificate have
 * no pin and use the system trust store.
 */
data class ServerConfig(val baseUrl: String, val spkiPin: String?) {
    val host: String get() = URI(baseUrl).host.orEmpty()

    fun isSameOrigin(url: String?): Boolean {
        if (url.isNullOrBlank()) return false
        return runCatching {
            val other = URI(url)
            val mine = URI(baseUrl)
            other.scheme.equals("https", ignoreCase = true) &&
                other.host.equals(mine.host, ignoreCase = true) &&
                effectivePort(other) == effectivePort(mine)
        }.getOrDefault(false)
    }

    private fun effectivePort(uri: URI): Int = if (uri.port == -1) 443 else uri.port
}

class ServerStore(context: Context) {
    private val preferences =
        context.applicationContext.getSharedPreferences("pantrypulse_server", Context.MODE_PRIVATE)

    fun load(): ServerConfig? {
        val baseUrl = preferences.getString(KEY_BASE_URL, null) ?: return null
        return ServerConfig(baseUrl, preferences.getString(KEY_PIN, null))
    }

    fun save(config: ServerConfig) {
        preferences.edit()
            .putString(KEY_BASE_URL, config.baseUrl)
            .apply { if (config.spkiPin == null) remove(KEY_PIN) else putString(KEY_PIN, config.spkiPin) }
            .apply()
    }

    fun clear() {
        preferences.edit().clear().apply()
    }

    private companion object {
        const val KEY_BASE_URL = "base_url"
        const val KEY_PIN = "spki_pin"
    }
}

object ServerAddress {
    /** Turns `192.168.1.50`, `pantry.local:8443` or `https://host/path` into `https://host[:port]`. */
    fun normalize(raw: String): String {
        var value = raw.trim()
        require(value.isNotEmpty()) { "Enter your server's address." }
        if (!value.contains("://")) {
            value = "https://$value"
        }
        val uri = runCatching { URI(value) }
            .getOrElse { throw IllegalArgumentException("That doesn't look like a server address.") }
        require(uri.scheme.equals("https", ignoreCase = true)) {
            "Use the https:// address of your server."
        }
        val host = uri.host ?: throw IllegalArgumentException("That doesn't look like a server address.")
        val port = if (uri.port == -1 || uri.port == 443) "" else ":${uri.port}"
        return "https://${host.lowercase()}$port"
    }
}

object TlsPins {
    fun spkiSha256(certificate: X509Certificate): String =
        Base64.getEncoder().encodeToString(
            MessageDigest.getInstance("SHA-256").digest(certificate.publicKey.encoded)
        )

    /** Short, readable form for people to compare with the server's setup log. */
    fun forPeople(pin: String): String = pin.take(24).chunked(4).joinToString(" ")
}

/** Trusts exactly one server public key, regardless of who signed the certificate. */
class PinnedTrustManager(private val pin: String) : X509TrustManager {
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        throw CertificateException("Client certificates are not supported.")
    }

    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        val leaf = chain?.firstOrNull() ?: throw CertificateException("The server sent no certificate.")
        if (TlsPins.spkiSha256(leaf) != pin) {
            throw CertificateException("The server's security certificate has changed.")
        }
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

/**
 * Accepts any certificate and remembers it. Used only to show a home server's
 * certificate to the user on first connection; nothing secret is sent over it.
 */
private class CapturingTrustManager : X509TrustManager {
    var leaf: X509Certificate? = null
        private set

    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        throw CertificateException("Client certificates are not supported.")
    }

    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        leaf = chain?.firstOrNull() ?: throw CertificateException("The server sent no certificate.")
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

sealed interface ProbeResult {
    /** The certificate is trusted by Android; no pin is needed. */
    data class Trusted(val config: ServerConfig) : ProbeResult

    /** A home server with its own certificate; the user must confirm [pin]. */
    data class NeedsTrust(val baseUrl: String, val pin: String) : ProbeResult

    data class Failed(val message: String) : ProbeResult
}

/**
 * TLS for the app's own connections, such as health sync.
 *
 * Android's built-in TLS doesn't offer post-quantum key exchange to apps
 * (tested on Android 17), so the app brings Conscrypt, which does by default.
 * Which certificates are trusted is still decided by Android or by the pin.
 */
private object AppTls {
    private val provider by lazy { Conscrypt.newProvider() }

    /** For servers with a certificate that Android trusts. */
    val systemTrust: SSLSocketFactory by lazy {
        val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
        factory.init(null as KeyStore?)
        socketFactory(factory.trustManagers.filterIsInstance<X509TrustManager>().first())
    }

    fun socketFactory(trustManager: X509TrustManager): SSLSocketFactory =
        SSLContext.getInstance("TLS", provider).apply { init(null, arrayOf(trustManager), null) }.socketFactory
}

object ServerHttp {
    private const val LIVE_PATH = "/api/health/live"

    fun open(config: ServerConfig, path: String): HttpsURLConnection {
        val connection = URL(config.baseUrl + path).openConnection() as HttpsURLConnection
        if (config.spkiPin == null) {
            connection.sslSocketFactory = AppTls.systemTrust
        } else {
            connection.sslSocketFactory = AppTls.socketFactory(PinnedTrustManager(config.spkiPin))
            // The pinned key identifies the server; home servers are reached by
            // IP address, which their self-signed certificate may not list.
            connection.hostnameVerifier = HostnameVerifier { _, _ -> true }
        }
        connection.connectTimeout = 15_000
        connection.readTimeout = 30_000
        return connection
    }

    /** Checks that [baseUrl] is a reachable PantryPulse server and how to trust it. Blocking. */
    fun probe(baseUrl: String): ProbeResult {
        val host = runCatching { URI(baseUrl).host }.getOrNull() ?: baseUrl
        try {
            val config = ServerConfig(baseUrl, null)
            return if (isLive(open(config, LIVE_PATH))) {
                ProbeResult.Trusted(config)
            } else {
                ProbeResult.Failed("$host answered, but it isn't a PantryPulse server.")
            }
        } catch (_: SSLException) {
            // Not trusted by Android: most likely a home server's own certificate.
        } catch (_: IOException) {
            return unreachable(host)
        }

        val capture = CapturingTrustManager()
        val connection = (URL(baseUrl + LIVE_PATH).openConnection() as HttpsURLConnection).apply {
            sslSocketFactory = AppTls.socketFactory(capture)
            hostnameVerifier = HostnameVerifier { _, _ -> true }
            connectTimeout = 15_000
            readTimeout = 15_000
        }
        val live = try {
            isLive(connection)
        } catch (_: IOException) {
            return unreachable(host)
        }
        val leaf = capture.leaf ?: return unreachable(host)
        if (!live) {
            return ProbeResult.Failed("$host answered, but it isn't a PantryPulse server.")
        }
        return ProbeResult.NeedsTrust(baseUrl, TlsPins.spkiSha256(leaf))
    }

    private fun isLive(connection: HttpsURLConnection): Boolean {
        connection.requestMethod = "GET"
        connection.setRequestProperty("Accept", "application/json")
        return try {
            connection.responseCode == 200 &&
                connection.inputStream.bufferedReader().use { it.readText() }.contains("\"status\"")
        } finally {
            connection.disconnect()
        }
    }

    private fun unreachable(host: String) = ProbeResult.Failed(
        "Couldn't reach $host. Check the address, and that this phone is on the same network as your server."
    )
}
