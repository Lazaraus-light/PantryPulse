import Foundation

let pairingPayloadType = "pantrypulse.health_bridge.v1"
let appleHealthProviderId = "apple_health"

struct BridgePairingPayload: Decodable {
    let type: String
    let baseURL: String
    let providerID: String
    let token: String

    enum CodingKeys: String, CodingKey {
        case type
        case baseURL = "base_url"
        case providerID = "provider_id"
        case token
    }

    func validated() throws -> BridgePairingPayload {
        guard type == pairingPayloadType else {
            throw BridgeError.invalidPairing("Unsupported pairing payload.")
        }

        guard providerID == appleHealthProviderId else {
            throw BridgeError.invalidPairing("Unsupported provider: \(providerID).")
        }

        guard normalizedBaseURL != nil else {
            throw BridgeError.invalidPairing("Backend URL must use HTTPS.")
        }

        guard !token.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw BridgeError.invalidPairing("Pairing payload is missing a token.")
        }

        return self
    }

    var normalizedBaseURL: URL? {
        let trimmed = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard !trimmed.isEmpty,
              let url = URL(string: trimmed),
              url.scheme?.lowercased() == "https",
              url.host?.isEmpty == false
        else {
            return nil
        }
        return url
    }
}

struct BridgeConfiguration: Equatable {
    let baseURL: URL
    let providerID: String
    let token: String
}

struct BridgeHealthSample: Encodable, Identifiable {
    var id: String { sourceSampleID }

    let kind: String
    let value: Double
    let unit: String
    let recordedAt: Date
    let sourceSampleID: String
    let metadata: [String: String]

    enum CodingKeys: String, CodingKey {
        case providerID = "provider_id"
        case sourceSampleID = "source_sample_id"
        case kind
        case value
        case unit
        case recordedAt = "recorded_at"
        case metadata
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.container(keyedBy: CodingKeys.self)
        try container.encode(appleHealthProviderId, forKey: .providerID)
        try container.encode(sourceSampleID, forKey: .sourceSampleID)
        try container.encode(kind, forKey: .kind)
        try container.encode(value, forKey: .value)
        try container.encode(unit, forKey: .unit)
        try container.encode(recordedAt, forKey: .recordedAt)
        try container.encode(metadata, forKey: .metadata)
    }
}

struct SyncReport: Equatable {
    let samplesRead: Int
    let inserted: Int
    let skipped: Int
}

enum SampleGroup: String, CaseIterable, Identifiable {
    case steps
    case activeCalories
    case workouts
    case sleep
    case weight
    case bodyFat

    var id: String { rawValue }

    var label: String {
        switch self {
        case .steps:
            return "Steps"
        case .activeCalories:
            return "Active calories"
        case .workouts:
            return "Workouts"
        case .sleep:
            return "Sleep"
        case .weight:
            return "Weight"
        case .bodyFat:
            return "Body fat"
        }
    }
}

enum BridgeError: LocalizedError {
    case missingConfiguration
    case invalidPairing(String)
    case healthUnavailable
    case invalidResponse(Int, String)

    var errorDescription: String? {
        switch self {
        case .missingConfiguration:
            return "Pair this bridge with PantryPulse before syncing."
        case .invalidPairing(let message):
            return message
        case .healthUnavailable:
            return "Apple Health is not available on this device."
        case .invalidResponse(let status, let body):
            if body.isEmpty {
                return "PantryPulse upload failed with HTTP \(status)."
            }
            return "PantryPulse upload failed with HTTP \(status): \(body)"
        }
    }
}
