package app.pantrypulse

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.lifecycle.lifecycleScope
import app.pantrypulse.net.ProbeResult
import app.pantrypulse.net.ServerAddress
import app.pantrypulse.net.ServerConfig
import app.pantrypulse.net.ServerHttp
import app.pantrypulse.net.ServerStore
import app.pantrypulse.net.TlsPins
import app.pantrypulse.sync.SyncState
import app.pantrypulse.sync.SyncWorker
import com.google.android.material.button.MaterialButton
import com.google.android.material.color.MaterialColors
import com.google.android.material.dialog.MaterialAlertDialogBuilder
import com.google.android.material.progressindicator.LinearProgressIndicator
import com.google.android.material.textfield.TextInputEditText
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.net.URI

/** First-run screen: use the public PantryPulse instance or a home server. */
class SetupActivity : AppCompatActivity() {
    private lateinit var addressInput: TextInputEditText
    private lateinit var publicButton: MaterialButton
    private lateinit var connectButton: MaterialButton
    private lateinit var progress: LinearProgressIndicator
    private lateinit var statusText: TextView
    private val store by lazy { ServerStore(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_setup)
        applySystemBarPadding(findViewById(R.id.setupRoot))

        addressInput = findViewById(R.id.addressInput)
        publicButton = findViewById(R.id.publicButton)
        connectButton = findViewById(R.id.connectButton)
        progress = findViewById(R.id.progress)
        statusText = findViewById(R.id.statusText)

        val publicUrl = BuildConfig.PUBLIC_SERVER_URL
        findViewById<TextView>(R.id.publicCaption).text =
            getString(R.string.setup_public_caption, URI(publicUrl).host)

        store.load()?.takeIf { it.baseUrl != publicUrl }?.let { current ->
            addressInput.setText(current.baseUrl.removePrefix("https://"))
        }

        publicButton.setOnClickListener { connect(publicUrl) }
        connectButton.setOnClickListener { connectToTypedAddress() }
        addressInput.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_GO) {
                connectToTypedAddress()
                true
            } else {
                false
            }
        }
    }

    private fun connectToTypedAddress() {
        val baseUrl = runCatching { ServerAddress.normalize(addressInput.text?.toString().orEmpty()) }
            .getOrElse { error ->
                showStatus(error.message)
                return
            }
        connect(baseUrl)
    }

    private fun connect(baseUrl: String) {
        setBusy(true, getString(R.string.setup_checking, URI(baseUrl).host))
        lifecycleScope.launch {
            val result = withContext(Dispatchers.IO) { ServerHttp.probe(baseUrl) }
            setBusy(false)
            when (result) {
                is ProbeResult.Trusted -> finishWith(result.config)
                is ProbeResult.NeedsTrust -> confirmTrust(result)
                is ProbeResult.Failed -> showStatus(result.message)
            }
        }
    }

    private fun confirmTrust(result: ProbeResult.NeedsTrust) {
        MaterialAlertDialogBuilder(this)
            .setTitle(R.string.trust_title)
            .setMessage(
                getString(R.string.trust_message, URI(result.baseUrl).host, TlsPins.forPeople(result.pin))
            )
            .setPositiveButton(R.string.trust_accept) { _, _ ->
                finishWith(ServerConfig(result.baseUrl, result.pin))
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    private fun finishWith(config: ServerConfig) {
        val previous = store.load()
        if (previous != null && previous.baseUrl != config.baseUrl) {
            // The health sync token belongs to the old server.
            SyncState(this).clear()
            SyncWorker.cancel(this)
        }
        store.save(config)
        startActivity(
            Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
        )
        finish()
    }

    private fun setBusy(busy: Boolean, message: String? = null) {
        progress.visibility = if (busy) View.VISIBLE else View.GONE
        publicButton.isEnabled = !busy
        connectButton.isEnabled = !busy
        addressInput.isEnabled = !busy
        showStatus(message, isError = false)
    }

    private fun showStatus(message: String?, isError: Boolean = true) {
        statusText.text = message.orEmpty()
        statusText.setTextColor(
            MaterialColors.getColor(
                statusText,
                if (isError) androidx.appcompat.R.attr.colorError
                else com.google.android.material.R.attr.colorOnSurfaceVariant
            )
        )
    }

    companion object {
        fun intent(context: Context) = Intent(context, SetupActivity::class.java)
    }
}

/** Pads a full-screen layout so content stays clear of the status bar, navigation bar and keyboard. */
internal fun applySystemBarPadding(view: View) {
    ViewCompat.setOnApplyWindowInsetsListener(view) { target, insets ->
        val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
        target.setPadding(bars.left, bars.top, bars.right, bars.bottom)
        WindowInsetsCompat.CONSUMED
    }
}
