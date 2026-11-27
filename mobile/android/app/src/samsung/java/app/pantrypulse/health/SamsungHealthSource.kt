package app.pantrypulse.health

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Looper
import androidx.activity.ComponentActivity
import com.samsung.android.sdk.health.data.HealthDataService
import com.samsung.android.sdk.health.data.HealthDataStore
import com.samsung.android.sdk.health.data.data.HealthDataPoint
import com.samsung.android.sdk.health.data.error.ResolvablePlatformException
import com.samsung.android.sdk.health.data.permission.AccessType
import com.samsung.android.sdk.health.data.permission.Permission
import com.samsung.android.sdk.health.data.request.DataType
import com.samsung.android.sdk.health.data.request.DataTypes
import com.samsung.android.sdk.health.data.request.LocalTimeFilter
import com.samsung.android.sdk.health.data.request.LocalTimeGroup
import com.samsung.android.sdk.health.data.request.LocalTimeGroupUnit
import com.samsung.android.sdk.health.data.request.Ordering
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.function.Consumer
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlin.coroutines.suspendCoroutine

object HealthSources {
    fun create(context: Context): HealthSource = SamsungHealthSource(context.applicationContext)
}

/**
 * Developer-only reader for the Samsung Health Data SDK. Works only with
 * Samsung Health developer mode unless the app is registered as a Samsung
 * partner; released builds use [HealthSources] from the healthconnect flavor.
 */
class SamsungHealthSource(context: Context) : HealthSource {
    override val providerId = "samsung_health"
    override val displayName = "Samsung Health"

    private val store: HealthDataStore = HealthDataService.getStore(context)

    private val permissions: Set<Permission> = setOf(
        Permission.of(DataTypes.STEPS, AccessType.READ),
        Permission.of(DataTypes.ACTIVITY_SUMMARY, AccessType.READ),
        Permission.of(DataTypes.SLEEP, AccessType.READ),
        Permission.of(DataTypes.BODY_COMPOSITION, AccessType.READ)
    )

    override fun availability() = HealthAvailability.AVAILABLE

    override fun installIntent(): Intent? = null

    override suspend fun hasPermissions(): Boolean = suspendCoroutine { continuation ->
        store.getGrantedPermissionsAsync(permissions).setCallback(
            Looper.getMainLooper(),
            Consumer { granted -> continuation.resume(granted.containsAll(permissions)) },
            Consumer { continuation.resume(false) }
        )
    }

    // The Samsung SDK has no background-read restriction of its own.
    override suspend fun canReadInBackground() = hasPermissions()

    override fun registerPermissionRequest(
        activity: ComponentActivity,
        onResult: (Boolean) -> Unit
    ): () -> Unit = {
        store.requestPermissionsAsync(permissions, activity).setCallback(
            Looper.getMainLooper(),
            Consumer { granted -> onResult(granted.containsAll(permissions)) },
            Consumer { error -> resolveOrFail(activity, error, onResult) }
        )
    }

    override suspend fun readSamples(days: Int): List<HealthSample> = withContext(Dispatchers.IO) {
        val today = LocalDate.now()
        val start = today.minusDays((days.coerceAtLeast(1) - 1).toLong()).atStartOfDay()
        val end = today.plusDays(1).atStartOfDay()
        val timeFilter = LocalTimeFilter.of(start, end)
        val dailyGroup = LocalTimeGroup.of(LocalTimeGroupUnit.DAILY, 1)

        val steps = store.aggregateDataAsync(
            DataType.StepsType.TOTAL.requestBuilder
                .setLocalTimeFilterWithGroup(timeFilter, dailyGroup)
                .setOrdering(Ordering.ASC)
                .build()
        ).get().dataList.mapNotNull { aggregate ->
            val value = aggregate.value ?: return@mapNotNull null
            dailyTotal("steps", value.toDouble(), aggregate.startTime)
        }
        val calories = store.aggregateDataAsync(
            DataType.ActivitySummaryType.TOTAL_ACTIVE_CALORIES_BURNED.requestBuilder
                .setLocalTimeFilterWithGroup(timeFilter, dailyGroup)
                .setOrdering(Ordering.ASC)
                .build()
        ).get().dataList.mapNotNull { aggregate ->
            val value = aggregate.value ?: return@mapNotNull null
            dailyTotal("calories_burned", value.toDouble(), aggregate.startTime)
        }
        val activeMinutes = store.aggregateDataAsync(
            DataType.ActivitySummaryType.TOTAL_ACTIVE_TIME.requestBuilder
                .setLocalTimeFilterWithGroup(timeFilter, dailyGroup)
                .setOrdering(Ordering.ASC)
                .build()
        ).get().dataList.mapNotNull { aggregate ->
            val value = aggregate.value ?: return@mapNotNull null
            dailyTotal("workout_minutes", value.toMinutes().toDouble(), aggregate.startTime)
        }

        steps + calories + activeMinutes + readSleep(timeFilter) + readBodyComposition(timeFilter)
    }

    private fun dailyTotal(kind: String, value: Double, dayStart: Instant): HealthSample? {
        if (value <= 0.0) return null
        val date = dayStart.atZone(ZoneId.systemDefault()).toLocalDate()
        return HealthSample(
            kind = kind,
            value = value,
            unit = unitFor(kind),
            recordedAt = date.dailySampleInstant(),
            sourceSampleId = "samsung_health:$kind:$date",
            metadata = metadata("daily_total")
        )
    }

    private fun readSleep(timeFilter: LocalTimeFilter): List<HealthSample> {
        val request = DataTypes.SLEEP.readDataRequestBuilder
            .setLocalTimeFilter(timeFilter)
            .setOrdering(Ordering.ASC)
            .build()
        return store.readDataAsync(request).get().dataList.mapNotNull { point ->
            val duration = point.getValue(DataType.SleepType.DURATION) ?: return@mapNotNull null
            pointSample(point, "sleep_minutes", duration.toMinutes().toDouble(), "sleep")
        }
    }

    private fun readBodyComposition(timeFilter: LocalTimeFilter): List<HealthSample> {
        val request = DataTypes.BODY_COMPOSITION.readDataRequestBuilder
            .setLocalTimeFilter(timeFilter)
            .setOrdering(Ordering.ASC)
            .build()
        return store.readDataAsync(request).get().dataList.flatMap { point ->
            listOfNotNull(
                point.getValue(DataType.BodyCompositionType.WEIGHT)?.let {
                    pointSample(point, "weight", it.toDouble(), "weight")
                },
                point.getValue(DataType.BodyCompositionType.BODY_FAT)?.let {
                    pointSample(point, "body_fat_percent", it.toDouble(), "body_fat")
                }
            )
        }
    }

    private fun pointSample(point: HealthDataPoint, kind: String, value: Double, idPrefix: String) =
        HealthSample(
            kind = kind,
            value = value,
            unit = unitFor(kind),
            recordedAt = point.startTime,
            sourceSampleId = "samsung_health:$idPrefix:${point.uid}",
            metadata = metadata("record")
        )

    private fun unitFor(kind: String) = when (kind) {
        "steps" -> "count"
        "calories_burned" -> "kcal"
        "weight" -> "kg"
        "body_fat_percent" -> "%"
        else -> "min"
    }

    private fun metadata(readMode: String) = mapOf(
        "bridge" to "android_samsung_health",
        "sdk" to "samsung-health-data-api-1.1.0",
        "read_mode" to readMode
    )

    private fun resolveOrFail(activity: Activity, error: Throwable, onResult: (Boolean) -> Unit) {
        if (error is ResolvablePlatformException && error.hasResolution) {
            error.resolve(activity)
        }
        onResult(false)
    }
}
