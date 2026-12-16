import CryptoKit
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
        let body = try encoder.encode(sample)
        request.httpBody = body
        request.setValue(Self.contentDigest(of: body), forHTTPHeaderField: "Content-Digest")

        let (data, response) = try await session.data(for: request, delegate: RefuseRedirects())
        guard let httpResponse = response as? HTTPURLResponse else {
            throw BridgeError.invalidResponse(0, "Missing HTTP response.")
        }

        if 200...299 ~= httpResponse.statusCode {
            return .inserted
        }
        if httpResponse.statusCode == 409 {
            return .skipped
        }

        let message = String(data: data, encoding: .utf8) ?? ""
        throw BridgeError.invalidResponse(httpResponse.statusCode, message)
    }

    /// SHA-256 for the Content-Digest header (RFC 9530), so the server can
    /// detect a damaged upload.
    static func contentDigest(of body: Data) -> String {
        "sha-256=:\(Data(SHA256.hash(data: body)).base64EncodedString()):"
    }

    private enum UploadStatus {
        case inserted
        case skipped
    }
}

/// A redirect could send health data and the token to another address, or over
/// an unencrypted connection.
private final class RefuseRedirects: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest
    ) async -> URLRequest? {
        nil
    }
}
