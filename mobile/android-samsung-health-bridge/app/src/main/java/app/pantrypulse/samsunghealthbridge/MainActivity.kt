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
import java.util.concurrent.Executors

class MainActivity : Activity() {
    private val executor = Executors.newSingleThreadExecutor()
    private lateinit var settings: BridgeSettings
    private lateinit var bridge: SamsungHealthBridge
    private lateinit var baseUrlInput: EditText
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
            text = "Bearer token"
            textSize = 14f
            setPadding(0, dp(14), 0, dp(4))
        })
        tokenInput = EditText(this).apply {
            hint = "Paste PantryPulse auth token"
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
        tokenInput.setText(settings.bearerToken())
    }

    private fun saveSettings() {
        settings.save(baseUrlInput.text.toString(), tokenInput.text.toString())
        showStatus("Settings saved.")
    }

    private fun startSync() {
        val baseUrl = baseUrlInput.text.toString().trim()
        val token = tokenInput.text.toString().trim()
        if (baseUrl.isEmpty() || token.isEmpty()) {
            showStatus("Backend URL and bearer token are required.")
            return
        }

        saveSettings()
        val days = daysInput.text.toString().toIntOrNull() ?: 7
        val client = PantryPulseClient(baseUrl, token)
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
}
