package app.pantrypulse.health

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.activity.ComponentActivity
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.HealthConnectFeatures
import androidx.health.connect.client.PermissionController
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.BodyFatRecord
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.Record
import androidx.health.connect.client.records.SleepSessionRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.WeightRecord
import androidx.health.connect.client.request.AggregateGroupByPeriodRequest
import androidx.health.connect.client.request.ReadRecordsRequest
import androidx.health.connect.client.time.TimeRangeFilter
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch
import java.time.Duration
import java.time.LocalDate
import java.time.Period
import java.time.ZoneId
import kotlin.reflect.KClass

object HealthSources {
    fun create(context: Context): HealthSource = HealthConnectSource(context.applicationContext)
}

/**
 * Reads from Health Connect, which Samsung Health, Google Fit, Fitbit, Garmin
 * Connect, Withings and others write to.
 */
class HealthConnectSource(private val context: Context) : HealthSource {
    override val providerId = "health_connect"
    override val displayName = "Health Connect"

    private val client by lazy { HealthConnectClient.getOrCreate(context) }

    private val readPermissions = setOf(
        HealthPermission.getReadPermission(StepsRecord::class),
        HealthPermission.getReadPermission(ActiveCaloriesBurnedRecord::class),
        HealthPermission.getReadPermission(ExerciseSessionRecord::class),
        HealthPermission.getReadPermission(SleepSessionRecord::class),
        HealthPermission.getReadPermission(WeightRecord::class),
        HealthPermission.getReadPermission(BodyFatRecord::class)
    )

    override fun availability(): HealthAvailability =
        when (HealthConnectClient.getSdkStatus(context, PROVIDER_PACKAGE)) {
            HealthConnectClient.SDK_AVAILABLE -> HealthAvailability.AVAILABLE
            HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED -> HealthAvailability.NEEDS_UPDATE
            // Built into Android 14+, so "unavailable" there means it can't be used
            // (for example in a work profile). Older versions need the app.
            else -> if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                HealthAvailability.UNSUPPORTED
            } else {
                HealthAvailability.NOT_INSTALLED
            }
        }

    override fun installIntent(): Intent =
        Intent(Intent.ACTION_VIEW).apply {
            setPackage("com.android.vending")
            data = Uri.parse("market://details?id=$PROVIDER_PACKAGE&url=healthconnect%3A%2F%2Fonboarding")
            putExtra("overlay", true)
            putExtra("callerId", context.packageName)
        }

    override suspend fun hasPermissions(): Boolean =
        client.permissionController.getGrantedPermissions().containsAll(readPermissions)

    override suspend fun canReadInBackground(): Boolean =
        backgroundReadSupported() &&
            HealthPermission.PERMISSION_READ_HEALTH_DATA_IN_BACKGROUND in
            client.permissionController.getGrantedPermissions()

    override fun registerPermissionRequest(
        activity: ComponentActivity,
        onResult: (Boolean) -> Unit
    ): () -> Unit {
        val launcher = activity.registerForActivityResult(
            PermissionController.createRequestPermissionResultContract()
        ) { granted -> onResult(granted.containsAll(readPermissions)) }

        return {
            val requested = if (backgroundReadSupported()) {
                readPermissions + HealthPermission.PERMISSION_READ_HEALTH_DATA_IN_BACKGROUND
            } else {
                readPermissions
            }
            activity.lifecycleScope.launch { launcher.launch(requested) }
        }
    }

    override suspend fun readSamples(days: Int): List<HealthSample> {
        val zone = ZoneId.systemDefault()
        val today = LocalDate.now(zone)
        val firstDay = today.minusDays((days.coerceAtLeast(1) - 1).toLong())
        val start = firstDay.atStartOfDay()
        val end = today.plusDays(1).atStartOfDay()

        return buildList {
            addAll(readDailyTotals(start, end))
            addAll(readSleep(firstDay, zone))
            addAll(readWeights(TimeRangeFilter.between(start, end)))
            addAll(readBodyFat(TimeRangeFilter.between(start, end)))
        }
    }

    /** Steps, active calories and exercise minutes as one total per day (Health Connect de-duplicates sources). */
    private suspend fun readDailyTotals(
        start: java.time.LocalDateTime,
        end: java.time.LocalDateTime
    ): List<HealthSample> {
        val buckets = client.aggregateGroupByPeriod(
            AggregateGroupByPeriodRequest(
                metrics = setOf(
                    StepsRecord.COUNT_TOTAL,
                    ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL,
                    ExerciseSessionRecord.EXERCISE_DURATION_TOTAL
                ),
                timeRangeFilter = TimeRangeFilter.between(start, end),
                timeRangeSlicer = Period.ofDays(1)
            )
        )
        return buckets.flatMap { bucket ->
            val date = bucket.startTime.toLocalDate()
            listOfNotNull(
                bucket.result[StepsRecord.COUNT_TOTAL]?.let {
                    dailyTotal("steps", it.toDouble(), "count", date)
                },
                bucket.result[ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL]?.let {
                    dailyTotal("calories_burned", it.inKilocalories, "kcal", date)
                },
                bucket.result[ExerciseSessionRecord.EXERCISE_DURATION_TOTAL]?.let {
                    dailyTotal("workout_minutes", it.toMinutes().toDouble(), "min", date)
                }
            )
        }
    }

    /** One sample per sleep session, filed under the day you woke up. */
    private suspend fun readSleep(firstDay: LocalDate, zone: ZoneId): List<HealthSample> {
        val filter = TimeRangeFilter.between(
            firstDay.minusDays(1).atStartOfDay(),
            LocalDate.now(zone).plusDays(1).atStartOfDay()
        )
        return readAll(SleepSessionRecord::class, filter).mapNotNull { session ->
            if (session.endTime.atZone(zone).toLocalDate().isBefore(firstDay)) {
                return@mapNotNull null
            }
            val awake = session.stages
                .filter { it.stage == SleepSessionRecord.STAGE_TYPE_AWAKE }
                .fold(Duration.ZERO) { total, stage -> total + Duration.between(stage.startTime, stage.endTime) }
            val minutes = (Duration.between(session.startTime, session.endTime) - awake).toMinutes()
            if (minutes <= 0) return@mapNotNull null
            HealthSample(
                kind = "sleep_minutes",
                value = minutes.toDouble(),
                unit = "min",
                recordedAt = session.endTime,
                sourceSampleId = "health_connect:sleep:${session.metadata.id}",
                metadata = recordMetadata(session)
            )
        }
    }

    private suspend fun readWeights(filter: TimeRangeFilter): List<HealthSample> =
        readAll(WeightRecord::class, filter).map { record ->
            HealthSample(
                kind = "weight",
                value = record.weight.inKilograms,
                unit = "kg",
                recordedAt = record.time,
                sourceSampleId = "health_connect:weight:${record.metadata.id}",
                metadata = recordMetadata(record)
            )
        }

    private suspend fun readBodyFat(filter: TimeRangeFilter): List<HealthSample> =
        readAll(BodyFatRecord::class, filter).map { record ->
            HealthSample(
                kind = "body_fat_percent",
                value = record.percentage.value,
                unit = "%",
                recordedAt = record.time,
                sourceSampleId = "health_connect:body_fat:${record.metadata.id}",
                metadata = recordMetadata(record)
            )
        }

    private suspend fun <T : Record> readAll(type: KClass<T>, filter: TimeRangeFilter): List<T> {
        val records = mutableListOf<T>()
        var pageToken: String? = null
        do {
            val response = client.readRecords(
                ReadRecordsRequest(type, filter, pageSize = 1000, pageToken = pageToken)
            )
            records += response.records
            pageToken = response.pageToken
        } while (!pageToken.isNullOrEmpty())
        return records
    }

    private fun dailyTotal(kind: String, value: Double, unit: String, date: LocalDate): HealthSample? {
        if (value <= 0.0) return null
        return HealthSample(
            kind = kind,
            value = value,
            unit = unit,
            recordedAt = date.dailySampleInstant(),
            sourceSampleId = "health_connect:$kind:$date",
            metadata = mapOf("bridge" to BRIDGE_ID, "read_mode" to "daily_total")
        )
    }

    private fun recordMetadata(record: Record): Map<String, String> = mapOf(
        "bridge" to BRIDGE_ID,
        "read_mode" to "record",
        "source_app" to record.metadata.dataOrigin.packageName
    )

    private fun backgroundReadSupported(): Boolean =
        client.features.getFeatureStatus(HealthConnectFeatures.FEATURE_READ_HEALTH_DATA_IN_BACKGROUND) ==
            HealthConnectFeatures.FEATURE_STATUS_AVAILABLE

    private companion object {
        const val PROVIDER_PACKAGE = "com.google.android.apps.healthdata"
        const val BRIDGE_ID = "android_health_connect"
    }
}
