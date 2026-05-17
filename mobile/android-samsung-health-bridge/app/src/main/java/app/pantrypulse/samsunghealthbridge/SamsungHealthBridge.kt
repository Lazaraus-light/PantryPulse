package app.pantrypulse.samsunghealthbridge

import android.app.Activity
import android.content.Context
import android.os.Looper
import com.samsung.android.sdk.health.data.HealthDataService
import com.samsung.android.sdk.health.data.HealthDataStore
import com.samsung.android.sdk.health.data.data.HealthDataPoint
import com.samsung.android.sdk.health.data.error.AuthorizationException
import com.samsung.android.sdk.health.data.error.HealthDataException
import com.samsung.android.sdk.health.data.error.InvalidRequestException
import com.samsung.android.sdk.health.data.error.PlatformInternalException
import com.samsung.android.sdk.health.data.error.ResolvablePlatformException
import com.samsung.android.sdk.health.data.permission.AccessType
import com.samsung.android.sdk.health.data.permission.Permission
import com.samsung.android.sdk.health.data.request.DataType
import com.samsung.android.sdk.health.data.request.DataTypes
import com.samsung.android.sdk.health.data.request.LocalTimeFilter
import com.samsung.android.sdk.health.data.request.LocalTimeGroup
import com.samsung.android.sdk.health.data.request.LocalTimeGroupUnit
import com.samsung.android.sdk.health.data.request.Ordering
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.ExecutorService
import java.util.function.Consumer
import kotlin.math.max

class SamsungHealthBridge(
    private val context: Context,
    private val executor: ExecutorService
) {
    private val store: HealthDataStore = HealthDataService.getStore(context.applicationContext)

    fun ensurePermissions(
        activity: Activity,
        onStatus: (String) -> Unit,
        onGranted: () -> Unit
    ) {
        val permissions = requiredPermissions()
        onStatus("Checking Samsung Health permissions.")
        store.getGrantedPermissionsAsync(permissions)
            .setCallback(
                Looper.getMainLooper(),
                Consumer { granted ->
                    if (granted.containsAll(permissions)) {
                        onStatus("Samsung Health permissions granted.")
                        onGranted()
                    } else {
                        val missing = permissions.toMutableSet().apply { removeAll(granted) }
                        onStatus("Requesting Samsung Health permissions.")
                        requestMissingPermissions(activity, missing, onStatus, onGranted)
                    }
                },
                Consumer { error -> handlePermissionError(activity, error, onStatus) }
            )
    }

    fun sync(
        days: Int,
        client: PantryPulseClient,
        onStatus: (String) -> Unit,
        onFinished: (SyncReport) -> Unit,
        onError: (Throwable) -> Unit
    ) {
        executor.execute {
            try {
                val safeDays = max(1, days)
                onStatus("Reading Samsung Health samples.")
                val samples = readSamples(safeDays)
                onStatus("Uploading ${samples.size} samples to PantryPulse.")
                val (inserted, skipped) = client.uploadSamples(samples)
                onFinished(SyncReport(samples.size, inserted, skipped))
            } catch (error: Throwable) {
                onError(error)
            }
        }
    }

    private fun requestMissingPermissions(
        activity: Activity,
        missing: Set<Permission>,
        onStatus: (String) -> Unit,
        onGranted: () -> Unit
    ) {
        store.requestPermissionsAsync(missing, activity)
            .setCallback(
                Looper.getMainLooper(),
                Consumer { granted ->
                    if (granted.containsAll(missing)) {
                        onStatus("Samsung Health permissions granted.")
                        onGranted()
                    } else {
                        onStatus("Samsung Health permissions were not granted.")
                    }
                },
                Consumer { error -> handlePermissionError(activity, error, onStatus) }
            )
    }

    private fun readSamples(days: Int): List<BridgeHealthSample> {
        val today = LocalDate.now()
        val startDate = today.minusDays((days - 1).toLong())
        val endExclusiveDate = today.plusDays(1)
        val start = startDate.atStartOfDay()
        val endExclusive = endExclusiveDate.atStartOfDay()
        val timeFilter = LocalTimeFilter.of(start, endExclusive)
        val dailyGroup = LocalTimeGroup.of(LocalTimeGroupUnit.DAILY, 1)

        return buildList {
            addAll(readStepSamples(timeFilter, dailyGroup))
            addAll(readActiveCalorieSamples(timeFilter, dailyGroup))
            addAll(readActiveMinuteSamples(timeFilter, dailyGroup))
            addAll(readSleepSamples(timeFilter))
            addAll(readBodyCompositionSamples(timeFilter))
        }
    }

    private fun readStepSamples(
        timeFilter: LocalTimeFilter,
        dailyGroup: LocalTimeGroup
    ): List<BridgeHealthSample> {
        val request = DataType.StepsType.TOTAL.requestBuilder
            .setLocalTimeFilterWithGroup(timeFilter, dailyGroup)
            .setOrdering(Ordering.ASC)
            .build()
        val response = store.aggregateDataAsync(request).get()
        return response.dataList.mapNotNull { aggregate ->
            val steps = aggregate.value ?: return@mapNotNull null
            aggregateSample("steps", steps.toDouble(), "count", aggregate.startTime.toLocalDate())
        }
    }

    private fun readActiveCalorieSamples(
        timeFilter: LocalTimeFilter,
        dailyGroup: LocalTimeGroup
    ): List<BridgeHealthSample> {
        val request = DataType.ActivitySummaryType.TOTAL_ACTIVE_CALORIES_BURNED.requestBuilder
            .setLocalTimeFilterWithGroup(timeFilter, dailyGroup)
            .setOrdering(Ordering.ASC)
            .build()
        val response = store.aggregateDataAsync(request).get()
        return response.dataList.mapNotNull { aggregate ->
            val kcal = aggregate.value ?: return@mapNotNull null
            aggregateSample(
                "calories_burned",
                kcal.toDouble(),
                "kcal",
                aggregate.startTime.toLocalDate()
            )
        }
    }

    private fun readActiveMinuteSamples(
        timeFilter: LocalTimeFilter,
        dailyGroup: LocalTimeGroup
    ): List<BridgeHealthSample> {
        val request = DataType.ActivitySummaryType.TOTAL_ACTIVE_TIME.requestBuilder
            .setLocalTimeFilterWithGroup(timeFilter, dailyGroup)
            .setOrdering(Ordering.ASC)
            .build()
        val response = store.aggregateDataAsync(request).get()
        return response.dataList.mapNotNull { aggregate ->
            val duration = aggregate.value ?: return@mapNotNull null
            aggregateSample(
                "workout_minutes",
                duration.toMinutes().toDouble(),
                "min",
                aggregate.startTime.toLocalDate()
            )
        }
    }

    private fun readSleepSamples(timeFilter: LocalTimeFilter): List<BridgeHealthSample> {
        val request = DataTypes.SLEEP.readDataRequestBuilder
            .setLocalTimeFilter(timeFilter)
            .setOrdering(Ordering.ASC)
            .build()
        val response = store.readDataAsync(request).get()
        return response.dataList.mapNotNull { point ->
            val duration = point.getValue(DataType.SleepType.DURATION) ?: return@mapNotNull null
            sampleFromPoint(
                point,
                "sleep_minutes",
                duration.toMinutes().toDouble(),
                "min",
                "sleep_minutes"
            )
        }
    }

    private fun readBodyCompositionSamples(timeFilter: LocalTimeFilter): List<BridgeHealthSample> {
        val request = DataTypes.BODY_COMPOSITION.readDataRequestBuilder
            .setLocalTimeFilter(timeFilter)
            .setOrdering(Ordering.ASC)
            .build()
        val response = store.readDataAsync(request).get()
        return response.dataList.flatMap { point ->
            buildList {
                point.getValue(DataType.BodyCompositionType.WEIGHT)?.let { weight ->
                    add(sampleFromPoint(point, "weight", weight.toDouble(), "kg", "weight"))
                }
                point.getValue(DataType.BodyCompositionType.BODY_FAT)?.let { bodyFat ->
                    add(
                        sampleFromPoint(
                            point,
                            "body_fat_percent",
                            bodyFat.toDouble(),
                            "%",
                            "body_fat_percent"
                        )
                    )
                }
            }
        }
    }

    private fun aggregateSample(
        kind: String,
        value: Double,
        unit: String,
        date: LocalDate
    ): BridgeHealthSample? {
        if (value <= 0.0) {
            return null
        }

        return BridgeHealthSample(
            kind = kind,
            value = value,
            unit = unit,
            recordedAt = date.atStartOfDay(ZoneId.systemDefault()).toInstant(),
            sourceSampleId = "samsung_health:$kind:$date",
            metadata = bridgeMetadata("aggregate")
        )
    }

    private fun sampleFromPoint(
        point: HealthDataPoint,
        kind: String,
        value: Double,
        unit: String,
        sourceSuffix: String
    ): BridgeHealthSample {
        return BridgeHealthSample(
            kind = kind,
            value = value,
            unit = unit,
            recordedAt = point.startTime,
            sourceSampleId = "samsung_health:$sourceSuffix:${point.uid}",
            metadata = bridgeMetadata("data_point")
        )
    }

    private fun bridgeMetadata(readMode: String): Map<String, String> =
        mapOf(
            "bridge" to "android_samsung_health",
            "sdk" to "samsung-health-data-api-1.1.0",
            "read_mode" to readMode
        )

    private fun requiredPermissions(): Set<Permission> =
        setOf(
            Permission.of(DataTypes.STEPS, AccessType.READ),
            Permission.of(DataTypes.ACTIVITY_SUMMARY, AccessType.READ),
            Permission.of(DataTypes.SLEEP, AccessType.READ),
            Permission.of(DataTypes.BODY_COMPOSITION, AccessType.READ)
        )

    private fun handlePermissionError(
        activity: Activity,
        error: Throwable,
        onStatus: (String) -> Unit
    ) {
        if (error is ResolvablePlatformException && error.hasResolution) {
            error.resolve(activity)
            return
        }

        val message = when (error) {
            is AuthorizationException -> "Samsung Health authorization failed."
            is InvalidRequestException -> "Samsung Health rejected the permission request."
            is PlatformInternalException -> "Samsung Health reported an internal error."
            is HealthDataException -> "Samsung Health is not ready: ${error.message.orEmpty()}"
            else -> error.message ?: "Samsung Health permission check failed."
        }
        onStatus(message)
    }

    private fun Instant.toLocalDate(): LocalDate =
        atZone(ZoneId.systemDefault()).toLocalDate()
}
