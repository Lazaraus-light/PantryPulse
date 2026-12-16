# PantryPulse Apple Health Bridge

Related documentation: [Project README](../../README.md), [API](../../API.md), [Architecture](../../ARCHITECTURE.md), [Security](../../SECURITY.md), [Deployment](../../DEPLOYMENT.md).

This folder contains a native SwiftUI iOS bridge that reads Apple Health data through HealthKit and uploads selected samples to PantryPulse through the existing encrypted backend API.

The web frontend cannot read Apple Health directly. Apple Health access belongs in a native iOS app with HealthKit entitlements, user-granted permissions, and explicit upload controls.

## Status

The Xcode project is checked in at:

```text
PantryPulseAppleHealthBridge.xcodeproj
```

The app can scan or paste PantryPulse pairing payloads, store the bridge token in Keychain, request HealthKit read access, normalize selected sample groups, and upload samples as `provider_id: apple_health`.

## Apple Requirements

- Apple Developer account.
- iOS app target with the HealthKit capability enabled.
- HealthKit entitlement: `com.apple.developer.healthkit`.
- Health privacy usage strings in `Info.plist`.
- Camera privacy usage string in `Info.plist` for QR pairing.
- Runtime authorization through `HKHealthStore`.
- Read queries limited to user-approved sample types and bounded time ranges.

Set your signing team in Xcode before deploying to a device.

## Build

1. Open `PantryPulseAppleHealthBridge.xcodeproj` in Xcode.
2. Select the `PantryPulseAppleHealthBridge` target.
3. Set your Apple development team and bundle identifier if needed.
4. Confirm the HealthKit capability is enabled.
5. Build and run on a physical iPhone.

Apple Health data is not available in the iOS Simulator, so use a real device for validation.

Reference docs:

- <https://developer.apple.com/documentation/healthkit>
- <https://developer.apple.com/documentation/healthkit/setting-up-healthkit>
- <https://developer.apple.com/documentation/healthkit/protecting-user-privacy>
- <https://developer.apple.com/documentation/healthkit/reading-data-from-healthkit>

## Pairing Payload

Create a bridge token in PantryPulse under `Settings > Devices`, choose `Apple Health`, then scan or paste the payload into the iOS bridge.

```json
{
  "type": "pantrypulse.health_bridge.v1",
  "base_url": "https://pantrypulse.example.com",
  "provider_id": "apple_health",
  "token": "raw-one-time-visible-bridge-token"
}
```

The raw bridge token is a secret. Store it in the iOS Keychain and never log it.
The bridge accepts only `https://` backend URLs in pairing payloads.

## Upload Endpoint

The bridge uploads selected samples to:

```text
POST /api/health/samples
Authorization: Bearer <bridge token>
Content-Digest: sha-256=:<base64 SHA-256 of the body>:
```

The server checks the hash before it stores the sample. The bridge doesn't follow redirects, so health data and the token only go to the paired address.

Payload shape:

```json
{
  "provider_id": "apple_health",
  "kind": "steps",
  "value": 7420,
  "unit": "count",
  "recorded_at": "2026-05-20T12:00:00Z",
  "source_sample_id": "apple_health:steps:2026-05-20",
  "metadata": {
    "bridge": "ios_apple_health",
    "sdk": "healthkit",
    "read_mode": "daily_aggregate"
  }
}
```

PantryPulse encrypts health sample payloads at rest. `source_sample_id` is stored as a blind index for deduplication rather than plaintext.

## Suggested HealthKit Mapping

| HealthKit source | PantryPulse kind | Unit | Notes |
| --- | --- | --- | --- |
| `HKQuantityTypeIdentifierStepCount` | `steps` | `count` | Aggregate by day or upload interval totals. |
| `HKQuantityTypeIdentifierActiveEnergyBurned` | `calories_burned` | `kcal` | Convert to kilocalories before upload. |
| `HKWorkout.duration` | `workout_minutes` | `min` | Include activity type and display label in metadata. |
| `HKQuantityTypeIdentifierBodyMass` | `weight` | `kg` | Convert to kilograms before upload. |
| `HKQuantityTypeIdentifierBodyFatPercentage` | `body_fat_percent` | `%` | Convert fraction values to percentage values. |
| `HKCategoryTypeIdentifierSleepAnalysis` | `sleep_minutes` | `min` | Sum asleep intervals, not time in bed, when available. |

## Native App Flow

1. Read or scan the PantryPulse pairing payload.
2. Validate `type === "pantrypulse.health_bridge.v1"` and `provider_id === "apple_health"`.
3. Store `base_url` and token in Keychain.
4. Ask the user which sample groups to sync.
5. Request HealthKit read authorization for those sample types.
6. Query only bounded date ranges and track the last successful sync locally.
7. Upload normalized samples one at a time to `/api/health/samples`.
8. Show sync results and let the user disconnect by deleting the local token.

The app lets the user sync a bounded 1 to 30 day window. Steps, active calories, and sleep are aggregated per day before upload; workouts and body metrics are uploaded as individual samples.

## Privacy And Security Notes

- Request only the HealthKit permissions needed for enabled sample groups.
- Do not upload samples automatically before the user confirms sync behavior.
- Use HTTPS with a device-trusted certificate outside local development.
- Keep raw HealthKit identifiers out of logs and UI.
- Do not send unrelated HealthKit metadata.
- Respect bridge token revocation; a revoked token returns an authorization error.
