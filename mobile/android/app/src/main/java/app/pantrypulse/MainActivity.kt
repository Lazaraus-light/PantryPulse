package app.pantrypulse

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.net.http.SslError
import android.os.Build
import android.os.Bundle
import android.view.View
import android.webkit.PermissionRequest
import android.webkit.SslErrorHandler
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.TextView
import androidx.activity.addCallback
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.lifecycle.lifecycleScope
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebMessageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.pantrypulse.health.HealthAvailability
import app.pantrypulse.health.HealthSource
import app.pantrypulse.health.HealthSources
import app.pantrypulse.net.ServerConfig
import app.pantrypulse.net.ServerStore
import app.pantrypulse.net.TlsPins
import app.pantrypulse.sync.SyncEngine
import app.pantrypulse.sync.SyncOutcome
import app.pantrypulse.sync.SyncState
import app.pantrypulse.sync.SyncWorker
import com.google.android.material.button.MaterialButton
import com.google.android.material.progressindicator.LinearProgressIndicator
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.time.Duration
import java.time.Instant

/**
 * Shows the PantryPulse web app from the chosen server and gives it access to
 * phone features: camera, files, and health sync through a message bridge
 * (`window.PantryPulseAndroid`) that only the server's own pages can use.
 */
class MainActivity : AppCompatActivity() {
    private lateinit var server: ServerConfig
    private lateinit var webView: WebView
    private lateinit var errorView: View
    private lateinit var pageProgress: LinearProgressIndicator
    private lateinit var health: HealthSource
    private lateinit var launchHealthPermissionRequest: () -> Unit
    private val syncState by lazy { SyncState(this) }

    private var pendingHealthPermission: CompletableDeferred<Boolean>? = null
    private var pendingCameraPermission: ((Boolean) -> Unit)? = null
    private var pendingFileChooser: ValueCallback<Array<Uri>>? = null
    private var pendingCaptureUri: Uri? = null
    private var pendingSaveFile: CompletableDeferred<Uri?>? = null
    private var replyProxy: JavaScriptReplyProxy? = null

    private val cameraPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
            pendingCameraPermission?.invoke(granted)
            pendingCameraPermission = null
        }

    private val fileChooser =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            deliverFiles(WebChromeClient.FileChooserParams.parseResult(result.resultCode, result.data))
        }

    private val takePicture =
        registerForActivityResult(ActivityResultContracts.TakePicture()) { saved ->
            deliverFiles(if (saved) pendingCaptureUri?.let { arrayOf(it) } else null)
        }

    private val createDocument =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            pendingSaveFile?.complete(if (result.resultCode == Activity.RESULT_OK) result.data?.data else null)
            pendingSaveFile = null
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        val saved = ServerStore(this).load()
        if (saved == null) {
            startActivity(SetupActivity.intent(this))
            finish()
            return
        }
        server = saved

        health = HealthSources.create(this)
        launchHealthPermissionRequest = health.registerPermissionRequest(this) { granted ->
            pendingHealthPermission?.complete(granted)
            pendingHealthPermission = null
        }

        setContentView(R.layout.activity_main)
        applySystemBarPadding(findViewById(R.id.mainRoot))
        webView = findViewById(R.id.webView)
        errorView = findViewById(R.id.errorView)
        pageProgress = findViewById(R.id.pageProgress)
        findViewById<MaterialButton>(R.id.retryButton).setOnClickListener { reload() }
        findViewById<MaterialButton>(R.id.changeServerButton).setOnClickListener { openSetup() }

        configureWebView()
        onBackPressedDispatcher.addCallback(this) {
            if (webView.canGoBack()) {
                webView.goBack()
            } else {
                isEnabled = false
                onBackPressedDispatcher.onBackPressed()
            }
        }

        if (savedInstanceState == null || webView.restoreState(savedInstanceState) == null) {
            webView.loadUrl("${server.baseUrl}/")
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (::webView.isInitialized) webView.saveState(outState)
    }

    override fun onResume() {
        super.onResume()
        if (!::server.isInitialized) return
        val lastSuccess = syncState.lastSuccessAt
        if (syncState.bridgeToken() != null &&
            (lastSuccess == null || Duration.between(lastSuccess, Instant.now()) > FOREGROUND_SYNC_INTERVAL)
        ) {
            lifecycleScope.launch {
                SyncEngine(this@MainActivity).run()
                pushStatus()
            }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun configureWebView() {
        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mediaPlaybackRequiresUserGesture = true
            userAgentString = "$userAgentString PantryPulseAndroid/${BuildConfig.VERSION_NAME}"
        }
        webView.webViewClient = PantryPulseWebViewClient()
        webView.webChromeClient = PantryPulseChromeClient()

        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(
                webView,
                BRIDGE_OBJECT_NAME,
                setOf(server.baseUrl)
            ) { _: WebView, message: WebMessageCompat, sourceOrigin: Uri, isMainFrame: Boolean, proxy: JavaScriptReplyProxy ->
                if (isMainFrame && server.isSameOrigin(sourceOrigin.toString())) {
                    replyProxy = proxy
                    message.data?.let { handleBridgeMessage(it, proxy) }
                }
            }
        }
    }

    private fun reload() {
        errorView.visibility = View.GONE
        webView.visibility = View.VISIBLE
        webView.loadUrl("${server.baseUrl}/")
    }

    private fun showError(title: Int, message: Int) {
        findViewById<TextView>(R.id.errorTitle).setText(title)
        findViewById<TextView>(R.id.errorMessage).text = getString(message, server.host)
        errorView.visibility = View.VISIBLE
        webView.visibility = View.INVISIBLE
        pageProgress.visibility = View.GONE
    }

    private fun openSetup() {
        startActivity(SetupActivity.intent(this))
    }

    private inner class PantryPulseWebViewClient : WebViewClient() {
        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            val url = request.url
            if (server.isSameOrigin(url.toString())) return false
            // Everything else (recipe sources, help links) opens in the browser.
            runCatching { startActivity(Intent(Intent.ACTION_VIEW, url)) }
            return true
        }

        override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
            pageProgress.visibility = View.VISIBLE
        }

        override fun onPageFinished(view: WebView, url: String?) {
            pageProgress.visibility = View.GONE
        }

        @SuppressLint("WebViewClientOnReceivedSslError")
        override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
            val pin = server.spkiPin
            val certificate = error.certificate.x509Certificate
            if (pin != null && certificate != null && server.isSameOrigin(error.url) &&
                TlsPins.spkiSha256(certificate) == pin
            ) {
                // The home server's own certificate, which the user trusted during setup.
                handler.proceed()
            } else {
                handler.cancel()
                showError(R.string.error_certificate_title, R.string.error_certificate_message)
            }
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame) {
                showError(R.string.error_offline_title, R.string.error_offline_message)
            }
        }
    }

    private inner class PantryPulseChromeClient : WebChromeClient() {
        override fun onPermissionRequest(request: PermissionRequest) {
            val wantsCamera = PermissionRequest.RESOURCE_VIDEO_CAPTURE in request.resources
            if (!wantsCamera || !server.isSameOrigin(request.origin.toString())) {
                request.deny()
                return
            }
            withCameraPermission { granted ->
                if (granted) {
                    request.grant(arrayOf(PermissionRequest.RESOURCE_VIDEO_CAPTURE))
                } else {
                    request.deny()
                }
            }
        }

        override fun onShowFileChooser(
            webView: WebView,
            callback: ValueCallback<Array<Uri>>,
            params: FileChooserParams
        ): Boolean {
            pendingFileChooser?.onReceiveValue(null)
            pendingFileChooser = callback
            val wantsPhoto = params.isCaptureEnabled &&
                params.acceptTypes.any { it.isBlank() || it.startsWith("image") }
            if (wantsPhoto) {
                withCameraPermission { granted -> if (granted) launchCamera() else launchPicker(params) }
            } else {
                launchPicker(params)
            }
            return true
        }
    }

    private fun withCameraPermission(onResult: (Boolean) -> Unit) {
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            onResult(true)
        } else {
            pendingCameraPermission = onResult
            cameraPermission.launch(Manifest.permission.CAMERA)
        }
    }

    private fun launchCamera() {
        val directory = File(cacheDir, "captures").apply { mkdirs() }
        directory.listFiles()?.forEach { it.delete() }
        val file = File(directory, "photo-${System.currentTimeMillis()}.jpg")
        val uri = FileProvider.getUriForFile(this, "$packageName.files", file)
        pendingCaptureUri = uri
        try {
            takePicture.launch(uri)
        } catch (_: ActivityNotFoundException) {
            deliverFiles(null)
        }
    }

    private fun launchPicker(params: WebChromeClient.FileChooserParams) {
        try {
            fileChooser.launch(params.createIntent())
        } catch (_: ActivityNotFoundException) {
            deliverFiles(null)
        }
    }

    private fun deliverFiles(uris: Array<Uri>?) {
        pendingFileChooser?.onReceiveValue(uris)
        pendingFileChooser = null
    }

    // --- Bridge to the web app -------------------------------------------------

    private fun handleBridgeMessage(raw: String, proxy: JavaScriptReplyProxy) {
        val message = runCatching { JSONObject(raw) }.getOrNull() ?: return
        val id = message.optString("id")
        lifecycleScope.launch {
            val reply = JSONObject().put("id", id)
            try {
                reply.put("ok", true).put("result", handleAction(message))
            } catch (error: Exception) {
                reply.put("ok", false).put("error", error.message ?: "The app couldn't do that.")
            }
            proxy.postMessage(reply.toString())
        }
    }

    private suspend fun handleAction(message: JSONObject): Any = when (message.optString("action")) {
        "status" -> status()
        "enableSync" -> {
            val token = message.optString("token").trim()
            require(token.isNotEmpty()) { "Missing health sync token." }
            syncState.savePairing(token, message.optString("tokenId").ifBlank { null })
            if (!health.hasPermissions()) requestHealthPermission()
            if (health.hasPermissions()) {
                SyncWorker.schedule(this)
                SyncEngine(this).run()
            }
            status()
        }
        "requestPermissions" -> {
            if (requestHealthPermission() && syncState.bridgeToken() != null) {
                SyncWorker.schedule(this)
                SyncEngine(this).run()
            }
            status()
        }
        "installHealthApp" -> {
            health.installIntent()?.let { intent ->
                runCatching { startActivity(intent) }
                    .onFailure { throw IllegalStateException("Couldn't open the app store.") }
            }
            JSONObject()
        }
        "syncNow" -> {
            SyncEngine(this).run().also { outcome ->
                if (outcome is SyncOutcome.NeedsPermission) requestHealthPermission()
            }
            status()
        }
        "disableSync" -> {
            val tokenId = syncState.tokenId()
            syncState.clear()
            SyncWorker.cancel(this)
            JSONObject().put("tokenId", tokenId ?: JSONObject.NULL)
        }
        "changeServer" -> {
            openSetup()
            JSONObject()
        }
        "saveFile" -> JSONObject().put("saved", saveFile(message))
        else -> throw IllegalArgumentException("Unknown request.")
    }

    private suspend fun requestHealthPermission(): Boolean {
        if (health.availability() != HealthAvailability.AVAILABLE) return false
        val result = CompletableDeferred<Boolean>()
        pendingHealthPermission = result
        launchHealthPermissionRequest()
        return result.await()
    }

    private suspend fun saveFile(message: JSONObject): Boolean {
        val name = message.optString("name").ifBlank { "pantrypulse.json" }
        val mimeType = message.optString("mimeType").ifBlank { "application/octet-stream" }
        val content = message.optString("content")
        val target = CompletableDeferred<Uri?>()
        pendingSaveFile = target
        createDocument.launch(
            Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(mimeType)
                .putExtra(Intent.EXTRA_TITLE, name)
        )
        val uri = target.await() ?: return false
        withContext(Dispatchers.IO) {
            contentResolver.openOutputStream(uri)?.use { it.write(content.toByteArray(Charsets.UTF_8)) }
                ?: throw IllegalStateException("Couldn't write the file.")
        }
        return true
    }

    private suspend fun status(): JSONObject {
        val availability = health.availability()
        val available = availability == HealthAvailability.AVAILABLE
        val permissions = available && runCatching { health.hasPermissions() }.getOrDefault(false)
        val background = available && runCatching { health.canReadInBackground() }.getOrDefault(false)
        return JSONObject()
            .put("appVersion", BuildConfig.VERSION_NAME)
            .put("platform", "android")
            .put("androidVersion", Build.VERSION.RELEASE)
            .put("providerId", health.providerId)
            .put("providerName", health.displayName)
            .put("availability", availability.wireName)
            .put("paired", syncState.bridgeToken() != null)
            .put("tokenId", syncState.tokenId() ?: JSONObject.NULL)
            .put("permissions", permissions)
            .put("background", background)
            .put("lastSyncAt", syncState.lastSuccessAt?.toString() ?: JSONObject.NULL)
            .put("lastError", syncState.lastError ?: JSONObject.NULL)
            .put("server", server.baseUrl)
            .put("selfSigned", server.spkiPin != null)
    }

    private suspend fun pushStatus() {
        val proxy = replyProxy ?: return
        proxy.postMessage(JSONObject().put("event", "status").put("result", status()).toString())
    }

    private companion object {
        const val BRIDGE_OBJECT_NAME = "PantryPulseAndroid"
        val FOREGROUND_SYNC_INTERVAL: Duration = Duration.ofMinutes(30)
    }
}
