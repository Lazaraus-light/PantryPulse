package app.pantrypulse.samsunghealthbridge

import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

class PantryPulseClient(
    baseUrl: String,
    private val bearerToken: String,
    private val providerId: String = "samsung_health"
) {
    private val samplesUrl = "${normalizeHttpsBaseUrl(baseUrl)}/api/health/samples"

    fun uploadSamples(samples: List<BridgeHealthSample>): Pair<Int, Int> {
        var inserted = 0
        var skipped = 0

        samples.forEach { sample ->
            when (postSample(sample)) {
                UploadStatus.Inserted -> inserted += 1
                UploadStatus.Skipped -> skipped += 1
            }
        }

        return inserted to skipped
    }

    private fun postSample(sample: BridgeHealthSample): UploadStatus {
        val connection = (URL(samplesUrl).openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            connectTimeout = 15_000
            readTimeout = 20_000
            doOutput = true
            setRequestProperty("Authorization", "Bearer $bearerToken")
            setRequestProperty("Content-Type", "application/json")
            setRequestProperty("Accept", "application/json")
        }

        connection.outputStream.use { output ->
            output.write(sample.toJson().toString().toByteArray(Charsets.UTF_8))
        }

        val status = connection.responseCode
        if (status in 200..299) {
            return UploadStatus.Inserted
        }
        if (status == HttpURLConnection.HTTP_CONFLICT) {
            return UploadStatus.Skipped
        }

        val body = connection.errorStream?.bufferedReader()?.use { it.readText() }.orEmpty()
        throw IllegalStateException("PantryPulse upload failed with HTTP $status $body")
    }

    private fun BridgeHealthSample.toJson(): JSONObject {
        val metadataJson = JSONObject()
        metadata.forEach { (key, value) -> metadataJson.put(key, value) }

        return JSONObject()
            .put("provider_id", providerId)
            .put("source_sample_id", sourceSampleId)
            .put("kind", kind)
            .put("value", value)
            .put("unit", unit)
            .put("recorded_at", recordedAt.toString())
            .put("metadata", metadataJson)
    }

    private enum class UploadStatus {
        Inserted,
        Skipped
    }

    private companion object {
        fun normalizeHttpsBaseUrl(rawValue: String): String {
            val normalized = rawValue.trim().trimEnd('/')
            val url = URL(normalized)
            require(url.protocol == "https" && !url.host.isNullOrBlank()) {
                "Backend URL must use HTTPS."
            }
            return normalized
        }
    }
}
