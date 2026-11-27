package app.pantrypulse.health

import android.content.Intent
import androidx.activity.ComponentActivity
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/** One value uploaded to `/api/health/samples`. */
data class HealthSample(
    val kind: String,
    val value: Double,
    val unit: String,
    val recordedAt: Instant,
    val sourceSampleId: String,
    val metadata: Map<String, String> = emptyMap()
)

enum class HealthAvailability(val wireName: String) {
    AVAILABLE("available"),
    NOT_INSTALLED("not_installed"),
    NEEDS_UPDATE("needs_update"),
    UNSUPPORTED("unsupported")
}

/**
 * A phone-side health data platform. The released app uses Health Connect;
 * the developer-only `samsung` flavor reads Samsung Health directly. Each
 * flavor provides `HealthSources.create(context)`.
 */
interface HealthSource {
    /** Backend provider ID, for example `health_connect`. */
    val providerId: String
    val displayName: String

    fun availability(): HealthAvailability

    /** Opens the store page to install or update the health platform, if there is one. */
    fun installIntent(): Intent?

    suspend fun hasPermissions(): Boolean

    suspend fun canReadInBackground(): Boolean

    /**
     * Registers the permission flow. Must be called before [activity] is started.
     * Returns a function that launches the request; [onResult] receives whether all
     * required read permissions are granted.
     */
    fun registerPermissionRequest(activity: ComponentActivity, onResult: (Boolean) -> Unit): () -> Unit

    /** Reads samples for the last [days] days, including today. Blocking or suspending I/O. */
    suspend fun readSamples(days: Int): List<HealthSample>
}

/**
 * Daily totals are stamped at local noon. The backend files samples under the
 * UTC date of `recorded_at`, and local midnight is the previous UTC day east of
 * Greenwich; noon keeps the date right for every UTC offset under 12 hours.
 */
fun LocalDate.dailySampleInstant(zone: ZoneId = ZoneId.systemDefault()): Instant =
    atTime(LocalTime.NOON).atZone(zone).toInstant()
