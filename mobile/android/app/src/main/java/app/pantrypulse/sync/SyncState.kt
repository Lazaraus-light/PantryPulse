package app.pantrypulse.sync

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.time.Instant
import java.time.LocalDate
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Health sync state. The bridge token (a scoped credential that can only
 * upload health samples) is encrypted with a key held in the Android Keystore.
 */
class SyncState(context: Context) {
    private val preferences =
        context.applicationContext.getSharedPreferences("pantrypulse_sync", Context.MODE_PRIVATE)

    fun bridgeToken(): String? {
        val encrypted = preferences.getString(KEY_TOKEN, null) ?: return null
        return runCatching { decrypt(encrypted) }.getOrNull()
    }

    fun tokenId(): String? = preferences.getString(KEY_TOKEN_ID, null)

    fun savePairing(token: String, tokenId: String?) {
        preferences.edit()
            .putString(KEY_TOKEN, encrypt(token))
            .apply { if (tokenId == null) remove(KEY_TOKEN_ID) else putString(KEY_TOKEN_ID, tokenId) }
            .remove(KEY_LAST_DATE)
            .remove(KEY_LAST_ERROR)
            .apply()
    }

    fun clear() {
        preferences.edit().clear().apply()
    }

    val lastSuccessAt: Instant?
        get() = preferences.getString(KEY_LAST_SUCCESS, null)?.let(Instant::parse)

    val lastSyncedDate: LocalDate?
        get() = preferences.getString(KEY_LAST_DATE, null)?.let(LocalDate::parse)

    val lastError: String?
        get() = preferences.getString(KEY_LAST_ERROR, null)

    fun recordSuccess(date: LocalDate) {
        preferences.edit()
            .putString(KEY_LAST_SUCCESS, Instant.now().toString())
            .putString(KEY_LAST_DATE, date.toString())
            .remove(KEY_LAST_ERROR)
            .apply()
    }

    fun recordError(message: String) {
        preferences.edit().putString(KEY_LAST_ERROR, message).apply()
    }

    private fun encrypt(value: String): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val ciphertext = cipher.doFinal(value.toByteArray(Charsets.UTF_8))
        return "${encode(cipher.iv)}:${encode(ciphertext)}"
    }

    private fun decrypt(value: String): String {
        val (iv, ciphertext) = value.split(":").takeIf { it.size == 2 }
            ?: throw IllegalStateException("Stored token is malformed.")
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, decode(iv)))
        return String(cipher.doFinal(decode(ciphertext)), Charsets.UTF_8)
    }

    private fun key(): SecretKey {
        val keyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        (keyStore.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }

        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setRandomizedEncryptionRequired(true)
                .build()
        )
        return generator.generateKey()
    }

    private fun encode(bytes: ByteArray) = Base64.encodeToString(bytes, Base64.NO_WRAP)

    private fun decode(value: String) = Base64.decode(value, Base64.NO_WRAP)

    private companion object {
        const val ANDROID_KEYSTORE = "AndroidKeyStore"
        const val KEY_ALIAS = "pantrypulse_bridge_token"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val KEY_TOKEN = "bridge_token"
        const val KEY_TOKEN_ID = "bridge_token_id"
        const val KEY_LAST_SUCCESS = "last_success_at"
        const val KEY_LAST_DATE = "last_synced_date"
        const val KEY_LAST_ERROR = "last_error"
    }
}
