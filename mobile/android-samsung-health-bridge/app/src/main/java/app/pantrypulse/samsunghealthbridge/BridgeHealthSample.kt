package app.pantrypulse.samsunghealthbridge

import java.time.Instant

data class BridgeHealthSample(
    val kind: String,
    val value: Double,
    val unit: String,
    val recordedAt: Instant,
    val sourceSampleId: String,
    val metadata: Map<String, String> = emptyMap()
)

data class SyncReport(
    val samplesRead: Int,
    val inserted: Int,
    val skipped: Int
)
