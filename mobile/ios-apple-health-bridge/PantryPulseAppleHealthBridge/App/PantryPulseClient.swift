import Foundation

final class PantryPulseClient {
    private let baseURL: URL
    private let token: String
    private let session: URLSession
    private let encoder: JSONEncoder

    init(baseURL: URL, token: String, session: URLSession = .shared) {
        self.baseURL = baseURL
        self.token = token
        self.session = session
        self.encoder = JSONEncoder()
        self.encoder.dateEncodingStrategy = .iso8601
    }

    func uploadSamples(_ samples: [BridgeHealthSample], progress: @escaping (Int, Int, Int) async -> Void) async throws -> SyncReport {
        var inserted = 0
        var skipped = 0

        for (index, sample) in samples.enumerated() {
            let result = try await uploadSample(sample)
            switch result {
            case .inserted:
                inserted += 1
            case .skipped:
                skipped += 1
            }
            await progress(index + 1, inserted, skipped)
        }

        return SyncReport(samplesRead: samples.count, inserted: inserted, skipped: skipped)
    }

    private func uploadSample(_ sample: BridgeHealthSample) async throws -> UploadStatus {
        let url = baseURL
            .appendingPathComponent("api")
            .appendingPathComponent("health")
            .appendingPathComponent("samples")
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.httpBody = try encoder.encode(sample)

        let (data, response) = try await session.data(for: request)
        guard let httpResponse = response as? HTTPURLResponse else {
            throw BridgeError.invalidResponse(0, "Missing HTTP response.")
        }

        if 200...299 ~= httpResponse.statusCode {
            return .inserted
        }
        if httpResponse.statusCode == 409 {
            return .skipped
        }

        let body = String(data: data, encoding: .utf8) ?? ""
        throw BridgeError.invalidResponse(httpResponse.statusCode, body)
    }

    private enum UploadStatus {
        case inserted
        case skipped
    }
}

