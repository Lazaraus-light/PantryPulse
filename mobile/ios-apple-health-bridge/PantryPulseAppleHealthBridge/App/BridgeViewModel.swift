import Foundation

@MainActor
final class BridgeViewModel: ObservableObject {
    @Published var pairingText = ""
    @Published var baseURLText = "Not paired"
    @Published var providerText = appleHealthProviderId
    @Published var hasToken = false
    @Published var selectedGroups: Set<SampleGroup> = Set(SampleGroup.allCases)
    @Published var syncDays = 7
    @Published var lastSyncText = "Never"
    @Published var statusMessage = "Create an Apple Health bridge token in PantryPulse Settings > Devices."
    @Published var isSyncing = false
    @Published var showingScanner = false

    private let settings: BridgeSettings
    private let healthBridge: AppleHealthBridge

    init(settings: BridgeSettings = BridgeSettings(), healthBridge: AppleHealthBridge = AppleHealthBridge()) {
        self.settings = settings
        self.healthBridge = healthBridge
        reload()
    }

    var isPaired: Bool {
        hasToken && baseURLText != "Not paired"
    }

    func reload() {
        selectedGroups = settings.enabledGroups()
        if let lastSyncDate = settings.lastSyncDate() {
            lastSyncText = DateFormatter.localizedString(from: lastSyncDate, dateStyle: .medium, timeStyle: .short)
        } else {
            lastSyncText = "Never"
        }

        do {
            if let configuration = try settings.configuration() {
                baseURLText = configuration.baseURL.absoluteString
                providerText = configuration.providerID
                hasToken = !configuration.token.isEmpty
            } else {
                baseURLText = "Not paired"
                providerText = appleHealthProviderId
                hasToken = false
            }
        } catch {
            statusMessage = error.localizedDescription
            baseURLText = "Not paired"
            hasToken = false
        }
    }

    func applyPairingText(_ rawPayload: String? = nil) {
        let raw = (rawPayload ?? pairingText).trimmingCharacters(in: .whitespacesAndNewlines)
        guard !raw.isEmpty else {
            statusMessage = "Paste or scan a PantryPulse pairing payload first."
            return
        }

        do {
            let payload = try JSONDecoder().decode(BridgePairingPayload.self, from: Data(raw.utf8)).validated()
            try settings.save(pairing: payload)
            pairingText = ""
            showingScanner = false
            reload()
            statusMessage = "Pairing applied for Apple Health."
        } catch {
            statusMessage = error.localizedDescription
        }
    }

    func scannerFailed(_ message: String) {
        showingScanner = false
        statusMessage = message
    }

    func setGroup(_ group: SampleGroup, enabled: Bool) {
        if enabled {
            selectedGroups.insert(group)
        } else {
            selectedGroups.remove(group)
        }
        settings.saveEnabledGroups(selectedGroups)
    }

    func requestHealthAccess() async {
        guard !selectedGroups.isEmpty else {
            statusMessage = "Choose at least one sample group."
            return
        }

        do {
            statusMessage = "Requesting Apple Health access."
            try await healthBridge.requestAuthorization(for: selectedGroups)
            statusMessage = "Apple Health access request completed."
        } catch {
            statusMessage = error.localizedDescription
        }
    }

    func sync() async {
        guard !selectedGroups.isEmpty else {
            statusMessage = "Choose at least one sample group."
            return
        }

        let configuration: BridgeConfiguration
        do {
            guard let loadedConfiguration = try settings.configuration() else {
                throw BridgeError.missingConfiguration
            }
            guard loadedConfiguration.providerID == appleHealthProviderId else {
                throw BridgeError.invalidPairing("Unsupported provider: \(loadedConfiguration.providerID).")
            }
            configuration = loadedConfiguration
        } catch {
            statusMessage = error.localizedDescription
            return
        }

        isSyncing = true
        defer { isSyncing = false }

        do {
            statusMessage = "Requesting Apple Health access."
            try await healthBridge.requestAuthorization(for: selectedGroups)

            statusMessage = "Reading Apple Health samples."
            let samples = try await healthBridge.readSamples(days: syncDays, groups: selectedGroups)
            guard !samples.isEmpty else {
                statusMessage = "No Apple Health samples found for the selected range."
                return
            }

            let client = PantryPulseClient(baseURL: configuration.baseURL, token: configuration.token)
            statusMessage = "Uploading \(samples.count) samples."
            let report = try await client.uploadSamples(samples) { [weak self] processed, inserted, skipped in
                await MainActor.run {
                    self?.statusMessage = "Uploaded \(processed)/\(samples.count). Inserted \(inserted), skipped \(skipped)."
                }
            }

            let now = Date()
            settings.saveLastSyncDate(now)
            lastSyncText = DateFormatter.localizedString(from: now, dateStyle: .medium, timeStyle: .short)
            statusMessage = "Sync complete. Read \(report.samplesRead), inserted \(report.inserted), skipped \(report.skipped)."
        } catch {
            statusMessage = error.localizedDescription
        }
    }

    func disconnect() {
        do {
            try settings.clear()
            reload()
            statusMessage = "Bridge settings removed from this device."
        } catch {
            statusMessage = error.localizedDescription
        }
    }
}

