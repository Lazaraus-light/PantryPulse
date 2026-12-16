package app.pantrypulse.net

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.DataInputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.security.KeyStore
import java.security.cert.X509Certificate
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLException
import kotlin.concurrent.thread

class ServerTlsTest {
    @get:Rule
    val folder = TemporaryFolder()

    private lateinit var keys: KeyStore
    private lateinit var pin: String

    @Before
    fun createCertificate() {
        val file = folder.root.resolve("server.p12")
        val keytool = ProcessBuilder(
            "${System.getProperty("java.home")}/bin/keytool", "-genkeypair", "-alias", "server",
            "-keyalg", "EC", "-groupname", "secp256r1", "-dname", "CN=localhost", "-ext", "SAN=DNS:localhost",
            "-storetype", "PKCS12", "-storepass", PASSWORD, "-keystore", file.path
        ).inheritIO().start()
        assertEquals(0, keytool.waitFor())
        keys = KeyStore.getInstance("PKCS12").apply { file.inputStream().use { load(it, PASSWORD.toCharArray()) } }
        pin = TlsPins.spkiSha256(keys.getCertificate("server") as X509Certificate)
    }

    @Test
    fun `offers post-quantum key exchange first`() {
        for (spkiPin in listOf(pin, null)) {
            val groups = offeredGroups(spkiPin)
            assertEquals("offered: $groups", X25519_MLKEM768, groups.first())
            assertTrue("X25519 is the fallback", X25519 in groups)
        }
    }

    @Test
    fun `accepts a home server with the trusted key`() {
        assertEquals(200, request(pin))
    }

    @Test
    fun `refuses a home server with another key`() {
        assertThrows(SSLException::class.java) { request("another key") }
    }

    @Test
    fun `refuses a self-signed certificate without a pin`() {
        assertThrows(SSLException::class.java) { request(spkiPin = null) }
    }

    /** Connects to a server without post-quantum support, so this also covers the fallback. */
    private fun request(spkiPin: String?): Int {
        val keyManagers = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm())
            .apply { init(keys, PASSWORD.toCharArray()) }.keyManagers
        val tls = SSLContext.getInstance("TLS").apply { init(keyManagers, null, null) }
        tls.serverSocketFactory.createServerSocket(0, 5, InetAddress.getLoopbackAddress()).use { server ->
            thread(isDaemon = true) {
                while (!server.isClosed) {
                    runCatching {
                        server.accept().use { socket ->
                            val lines = socket.getInputStream().bufferedReader()
                            lines.lineSequence().takeWhile { it.isNotEmpty() }.count()
                            socket.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".toByteArray())
                        }
                    }
                }
            }
            return ServerHttp.open(ServerConfig("https://localhost:${server.localPort}", spkiPin), "/").responseCode
        }
    }

    private fun offeredGroups(spkiPin: String?): List<Int> {
        ServerSocket(0, 5, InetAddress.getLoopbackAddress()).use { server ->
            val groups = CompletableFuture<List<Int>>()
            thread(isDaemon = true) {
                runCatching { server.accept().use { supportedGroups(DataInputStream(it.getInputStream())) } }
                    .fold(groups::complete, groups::completeExceptionally)
            }
            runCatching {
                ServerHttp.open(ServerConfig("https://localhost:${server.localPort}", spkiPin), "/").responseCode
            }
            return groups.get(10, TimeUnit.SECONDS)
        }
    }

    /** Reads the supported_groups extension of a TLS ClientHello (RFC 8446, sections 4.1.2 and 4.2.7). */
    private fun supportedGroups(input: DataInputStream): List<Int> {
        input.skipNBytes(5 + 4 + 2 + 32) // record header, handshake header, version, random
        input.skipNBytes(input.readUnsignedByte().toLong()) // session id
        input.skipNBytes(input.readUnsignedShort().toLong()) // cipher suites
        input.skipNBytes(input.readUnsignedByte().toLong()) // compression methods
        input.readUnsignedShort() // length of all extensions
        while (true) {
            val type = input.readUnsignedShort()
            val length = input.readUnsignedShort()
            if (type == SUPPORTED_GROUPS) {
                return List(input.readUnsignedShort() / 2) { input.readUnsignedShort() }
            }
            input.skipNBytes(length.toLong())
        }
    }

    private companion object {
        const val PASSWORD = "test-password"
        const val SUPPORTED_GROUPS = 10
        const val X25519 = 0x001D
        const val X25519_MLKEM768 = 0x11EC
    }
}
