package app.pantrypulse.sync

import android.content.Context
import app.pantrypulse.health.HealthAvailability
import app.pantrypulse.health.HealthSample
import app.pantrypulse.health.HealthSources
import app.pantrypulse.net.ContentDigest
import app.pantrypulse.net.ServerConfig
import app.pantrypulse.net.ServerHttp
import app.pantrypulse.net.ServerStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.IOException
import java.time.LocalDate
import java.time.temporal.ChronoUnit

sealed interface SyncOutcome {
    data class Success(val uploaded: Int) : SyncOutcome
    data object NotPaired : SyncOutcome
    data object Unavailable : SyncOutcome
    data object NeedsPermission : SyncOutcome
    /** Health Connect only allows background reads with an extra permission. */
    data object BackgroundNotAllowed : SyncOutcome
    data object TokenRejected : SyncOutcome
    data class RateLimited(val uploaded: Int) : SyncOutcome
    data class Failed(val message: String) : SyncOutcome
}

/**
 * Reads recent samples from the phone's health platform and uploads them.
 *
 * Every sample is sent with `replace_existing`, so re-uploading is harmless and
 * running daily totals (today's steps) are updated in place on the server.
 */
class SyncEngine(context: Context) {
    private val appContext = context.applicationContext
    private val state = SyncState(appContext)

    suspend fun run(): SyncOutcome = lock.withLock {
        withContext(Dispatchers.IO) {
            val outcome = runCatching { runLocked() }.getOrElse { error ->
                when (error) {
                    is SecurityException -> SyncOutcome.BackgroundNotAllowed
                    is IOException -> SyncOutcome.Failed("Couldn't reach your PantryPulse server.")
                    else -> SyncOutcome.Failed(error.message ?: "Health sync failed.")
                }
            }
            when (outcome) {
                is SyncOutcome.Failed -> state.recordError(outcome.message)
                is SyncOutcome.TokenRejected ->
                    state.recordError("PantryPulse no longer accepts this phone. Turn health sync off and on again.")
                is SyncOutcome.RateLimited ->
                    state.recordError("Uploaded ${outcome.uploaded} values; the rest will follow on the next sync.")
                else -> Unit
            }
            outcome
        }
    }

    private suspend fun runLocked(): SyncOutcome {
        val server = ServerStore(appContext).load() ?: return SyncOutcome.NotPaired
        val token = state.bridgeToken() ?: return SyncOutcome.NotPaired
        val source = HealthSources.create(appContext)
        if (source.availability() != HealthAvailability.AVAILABLE) return SyncOutcome.Unavailable
        if (!source.hasPermissions()) return SyncOutcome.NeedsPermission

        val today = LocalDate.now()
        val days = state.lastSyncedDate
            ?.let { ChronoUnit.DAYS.between(it, today).toInt() + 1 }
            ?.coerceIn(2, MAX_DAYS)
            ?: FIRST_SYNC_DAYS
        val samples = source.readSamples(days)

        var uploaded = 0
        for (sample in samples) {
            when (val status = upload(server, token, source.providerId, sample)) {
                in 200..299 -> uploaded += 1
                401, 403 -> return SyncOutcome.TokenRejected
                429 -> return SyncOutcome.RateLimited(uploaded)
                else -> return SyncOutcome.Failed("PantryPulse rejected a health value (HTTP $status).")
            }
        }

        state.recordSuccess(today)
        return SyncOutcome.Success(uploaded)
    }

    private fun upload(server: ServerConfig, token: String, providerId: String, sample: HealthSample): Int {
        val body = JSONObject()
            .put("provider_id", providerId)
            .put("source_sample_id", sample.sourceSampleId)
            .put("kind", sample.kind)
            .put("value", sample.value)
            .put("unit", sample.unit)
            .put("recorded_at", sample.recordedAt.toString())
            .put("metadata", JSONObject(sample.metadata))
            .put("replace_existing", true)
            .toString()
            .toByteArray(Charsets.UTF_8)

        val connection = ServerHttp.open(server, "/api/health/samples").apply {
            requestMethod = "POST"
            doOutput = true
            setRequestProperty("Authorization", "Bearer $token")
            setRequestProperty("Content-Type", "application/json")
            setRequestProperty("Accept", "application/json")
            setRequestProperty(ContentDigest.HEADER, ContentDigest.of(body))
        }
        return try {
            connection.outputStream.use { it.write(body) }
            connection.responseCode
        } finally {
            connection.disconnect()
        }
    }

    private companion object {
        val lock = Mutex()
        const val FIRST_SYNC_DAYS = 14
        const val MAX_DAYS = 30
    }
}
