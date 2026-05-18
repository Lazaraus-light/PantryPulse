package app.pantrypulse.samsunghealthbridge

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class BridgeSettings(context: Context) {
    private val preferences: SharedPreferences =
        context.getSharedPreferences("pantrypulse_bridge_settings", Context.MODE_PRIVATE)

    fun save(baseUrl: String, token: String, providerId: String) {
        val editor = preferences.edit()
            .putString("base_url", baseUrl.trim())
            .putString("provider_id", providerId.trim().ifBlank { DEFAULT_PROVIDER_ID })

        if (token.isNotBlank()) {
            editor
                .putString("bearer_token", encrypt(token.trim()))
        } else {
            editor
                .remove("bearer_token")
        }
        editor.apply()
    }

    fun baseUrl(): String = preferences.getString("base_url", "") ?: ""

    fun providerId(): String = preferences.getString("provider_id", DEFAULT_PROVIDER_ID) ?: DEFAULT_PROVIDER_ID

    fun bearerToken(): String {
        val encrypted = preferences.getString("bearer_token", null) ?: return ""
        return runCatching { decrypt(encrypted) }.getOrDefault("")
    }

    private fun encrypt(value: String): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val ciphertext = cipher.doFinal(value.toByteArray(Charsets.UTF_8))
        return "${encode(cipher.iv)}:${encode(ciphertext)}"
    }

    private fun decrypt(value: String): String {
        val parts = value.split(":")
        if (parts.size != 2) {
            return ""
        }

        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(
            Cipher.DECRYPT_MODE,
            getOrCreateKey(),
            GCMParameterSpec(128, Base64.decode(parts[0], Base64.NO_WRAP))
        )
        return String(cipher.doFinal(Base64.decode(parts[1], Base64.NO_WRAP)), Charsets.UTF_8)
    }

    private fun getOrCreateKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keyStore.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)?.let {
            return it.secretKey
        }

        val keyGenerator =
            KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setRandomizedEncryptionRequired(true)
            .build()
        keyGenerator.init(spec)
        return keyGenerator.generateKey()
    }

    private fun encode(bytes: ByteArray): String = Base64.encodeToString(bytes, Base64.NO_WRAP)

    companion object {
        private const val DEFAULT_PROVIDER_ID = "samsung_health"
        private const val KEY_ALIAS = "pantrypulse_samsung_health_bridge"
        private const val TRANSFORMATION = "AES/GCM/NoPadding"
    }
}
