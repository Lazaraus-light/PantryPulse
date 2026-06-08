package app.pantrypulse.samsunghealthbridge

import android.app.Activity
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject
import java.net.URL
import java.util.concurrent.Executors

class MainActivity : Activity() {
    private val executor = Executors.newSingleThreadExecutor()
    private lateinit var settings: BridgeSettings
    private lateinit var bridge: SamsungHealthBridge
    private lateinit var pairingInput: EditText
    private lateinit var baseUrlInput: EditText
    private lateinit var providerInput: EditText
    private lateinit var tokenInput: EditText
    private lateinit var daysInput: EditText
    private lateinit var statusText: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        settings = BridgeSettings(this)
        bridge = SamsungHealthBridge(this, executor)
        setContentView(createContentView())
        loadSettings()
    }

    override fun onDestroy() {
        executor.shutdown()
        super.onDestroy()
    }

    private fun createContentView(): ScrollView {
        val density = resources.displayMetrics.density
        fun dp(value: Int): Int = (value * density).toInt()

        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(20), dp(20), dp(20))
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }

        content.addView(TextView(this).apply {
            text = "PantryPulse Samsung Health"
            textSize = 22f
            setTypeface(typeface, android.graphics.Typeface.BOLD)
        })

        content.addView(TextView(this).apply {
            text = "Pairing payload"
            textSize = 14f
            setPadding(0, dp(18), 0, dp(4))
        })
        pairingInput = EditText(this).apply {
            hint = "{\"type\":\"pantrypulse.health_bridge.v1\",...}"
            inputType = InputType.TYPE_CLASS_TEXT or
                InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            minLines = 3
            gravity = Gravity.TOP or Gravity.START
            setSingleLine(false)
        }
        content.addView(pairingInput)

        content.addView(Button(this).apply {
            text = "Apply pairing"
            setOnClickListener { applyPairingPayload() }
        })

        content.addView(TextView(this).apply {
            text = "Backend URL"
            textSize = 14f
            setPadding(0, dp(18), 0, dp(4))
        })
        baseUrlInput = EditText(this).apply {
            hint = "https://your-host.example"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setSingleLine(true)
        }
        content.addView(baseUrlInput)

        content.addView(TextView(this).apply {
            text = "Provider"
            textSize = 14f
            setPadding(0, dp(14), 0, dp(4))
        })
        providerInput = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            setSingleLine(true)
            setText(SUPPORTED_PROVIDER_ID)
        }
        content.addView(providerInput)

        content.addView(TextView(this).apply {
            text = "Bridge token"
            textSize = 14f
            setPadding(0, dp(14), 0, dp(4))
        })
        tokenInput = EditText(this).apply {
            hint = "Paste Settings > Devices token"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            setSingleLine(true)
        }
        content.addView(tokenInput)

        content.addView(TextView(this).apply {
            text = "Days to sync"
            textSize = 14f
            setPadding(0, dp(14), 0, dp(4))
        })
        daysInput = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_NUMBER
            setText("7")
            setSingleLine(true)
        }
        content.addView(daysInput)

        content.addView(Button(this).apply {
            text = "Save"
            setOnClickListener { saveSettings() }
        })

        content.addView(Button(this).apply {
            text = "Connect Samsung Health"
            setOnClickListener {
                bridge.ensurePermissions(
                    this@MainActivity,
                    ::showStatus,
                    { showStatus("Samsung Health is ready.") }
                )
            }
        })

        content.addView(Button(this).apply {
            text = "Sync"
            setOnClickListener { startSync() }
        })

        statusText = TextView(this).apply {
            text = "Not connected."
            textSize = 15f
            gravity = Gravity.START
            setPadding(0, dp(18), 0, 0)
        }
        content.addView(statusText)

        return ScrollView(this).apply { addView(content) }
    }

    private fun loadSettings() {
        baseUrlInput.setText(settings.baseUrl())
        providerInput.setText(settings.providerId())
        tokenInput.setText(settings.bearerToken())
    }

    private fun saveSettings() {
        val baseUrl = runCatching { normalizeHttpsBaseUrl(baseUrlInput.text.toString()) }
            .getOrElse { error ->
                showStatus(error.message ?: "Backend URL must use HTTPS.")
                return
            }
        settings.save(
            baseUrl,
            tokenInput.text.toString(),
            providerInput.text.toString()
        )
        baseUrlInput.setText(baseUrl)
        showStatus("Settings saved.")
    }

    private fun applyPairingPayload() {
        val rawPayload = pairingInput.text.toString().trim()
        if (rawPayload.isEmpty()) {
            showStatus("Pairing payload is required.")
            return
        }

        val payload = runCatching { parsePairingPayload(rawPayload) }
            .getOrElse { error ->
                showStatus(error.message ?: "Invalid pairing payload.")
                return
            }

        if (payload.providerId != SUPPORTED_PROVIDER_ID) {
            showStatus("Unsupported provider: ${payload.providerId}.")
            return
        }

        baseUrlInput.setText(payload.baseUrl)
        providerInput.setText(payload.providerId)
        tokenInput.setText(payload.token)
        pairingInput.setText("")
        saveSettings()
        showStatus("Pairing settings applied.")
    }

    private fun parsePairingPayload(rawPayload: String): BridgePairingPayload {
        val payload = JSONObject(rawPayload)
        if (payload.optString("type") != PAIRING_PAYLOAD_TYPE) {
            throw IllegalArgumentException("Unsupported pairing payload.")
        }

        val baseUrl = normalizeHttpsBaseUrl(payload.optString("base_url"))
        val providerId = payload.optString("provider_id", SUPPORTED_PROVIDER_ID).trim()
        val token = payload.optString("token").trim()
        if (baseUrl.isEmpty() || token.isEmpty()) {
            throw IllegalArgumentException("Pairing payload is missing backend URL or token.")
        }
        if (providerId.isEmpty()) {
            throw IllegalArgumentException("Pairing payload is missing provider.")
        }

        return BridgePairingPayload(baseUrl, providerId, token)
    }

    private fun startSync() {
        val baseUrl = runCatching { normalizeHttpsBaseUrl(baseUrlInput.text.toString()) }
            .getOrElse { error ->
                showStatus(error.message ?: "Backend URL must use HTTPS.")
                return
            }
        val providerId = providerInput.text.toString().trim().ifBlank { SUPPORTED_PROVIDER_ID }
        val token = tokenInput.text.toString().trim()
        if (baseUrl.isEmpty() || token.isEmpty()) {
            showStatus("Backend URL and bridge token are required.")
            return
        }
        if (providerId != SUPPORTED_PROVIDER_ID) {
            showStatus("Unsupported provider: $providerId.")
            return
        }

        saveSettings()
        val days = daysInput.text.toString().toIntOrNull() ?: 7
        val client = PantryPulseClient(baseUrl, token, providerId)
        bridge.ensurePermissions(
            this,
            ::showStatus,
            {
                bridge.sync(
                    days,
                    client,
                    ::showStatus,
                    { report ->
                        showStatus(
                            "Sync complete. Read ${report.samplesRead}, inserted ${report.inserted}, skipped ${report.skipped}."
                        )
                    },
                    { error -> showStatus(error.message ?: "Samsung Health sync failed.") }
                )
            }
        )
    }

    private fun showStatus(message: String) {
        runOnUiThread { statusText.text = message }
    }

    private fun normalizeHttpsBaseUrl(rawValue: String): String {
        val normalized = rawValue.trim().trimEnd('/')
        if (normalized.isEmpty()) {
            throw IllegalArgumentException("Backend URL is required.")
        }

        val url = runCatching { URL(normalized) }
            .getOrElse { throw IllegalArgumentException("Backend URL must be a valid HTTPS URL.") }
        if (url.protocol != "https" || url.host.isNullOrBlank()) {
            throw IllegalArgumentException("Backend URL must use HTTPS.")
        }

        return normalized
    }

    private data class BridgePairingPayload(
        val baseUrl: String,
        val providerId: String,
        val token: String
    )

    companion object {
        private const val PAIRING_PAYLOAD_TYPE = "pantrypulse.health_bridge.v1"
        private const val SUPPORTED_PROVIDER_ID = "samsung_health"
    }
}
