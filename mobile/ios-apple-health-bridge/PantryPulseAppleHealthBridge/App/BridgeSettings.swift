import Foundation

final class BridgeSettings {
    private let defaults: UserDefaults
    private let keychain: KeychainStore

    private let baseURLKey = "pantrypulse.bridge.base_url"
    private let providerIDKey = "pantrypulse.bridge.provider_id"
    private let enabledGroupsKey = "pantrypulse.bridge.enabled_groups"
    private let lastSyncKey = "pantrypulse.bridge.last_sync_at"
    private let tokenAccount = "bridge_token"

    init(defaults: UserDefaults = .standard, keychain: KeychainStore = KeychainStore()) {
        self.defaults = defaults
        self.keychain = keychain
    }

    func configuration() throws -> BridgeConfiguration? {
        guard
            let baseURLValue = defaults.string(forKey: baseURLKey),
            let baseURL = URL(string: baseURLValue),
            let token = try keychain.read(account: tokenAccount),
            !token.isEmpty
        else {
            return nil
        }

        return BridgeConfiguration(
            baseURL: baseURL,
            providerID: defaults.string(forKey: providerIDKey) ?? appleHealthProviderId,
            token: token
        )
    }

    func save(pairing: BridgePairingPayload) throws {
        guard let baseURL = pairing.normalizedBaseURL else {
            throw BridgeError.invalidPairing("Pairing payload has an invalid backend URL.")
        }

        defaults.set(baseURL.absoluteString, forKey: baseURLKey)
        defaults.set(pairing.providerID, forKey: providerIDKey)
        try keychain.save(pairing.token.trimmingCharacters(in: .whitespacesAndNewlines), account: tokenAccount)
    }

    func clear() throws {
        defaults.removeObject(forKey: baseURLKey)
        defaults.removeObject(forKey: providerIDKey)
        defaults.removeObject(forKey: lastSyncKey)
        try keychain.delete(account: tokenAccount)
    }

    func enabledGroups() -> Set<SampleGroup> {
        guard let stored = defaults.array(forKey: enabledGroupsKey) as? [String] else {
            return Set(SampleGroup.allCases)
        }
        let groups = stored.compactMap(SampleGroup.init(rawValue:))
        return groups.isEmpty ? Set(SampleGroup.allCases) : Set(groups)
    }

    func saveEnabledGroups(_ groups: Set<SampleGroup>) {
        defaults.set(groups.map(\.rawValue).sorted(), forKey: enabledGroupsKey)
    }

    func lastSyncDate() -> Date? {
        guard let value = defaults.object(forKey: lastSyncKey) as? Date else {
            return nil
        }
        return value
    }

    func saveLastSyncDate(_ date: Date) {
        defaults.set(date, forKey: lastSyncKey)
    }
}

