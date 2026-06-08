# PantryPulse Samsung Health Bridge

Related documentation: [Project README](../../README.md), [API](../../API.md), [Architecture](../../ARCHITECTURE.md), [Security](../../SECURITY.md), [Deployment](../../DEPLOYMENT.md).

This Android bridge reads Samsung Health data on the user's phone and uploads daily health samples to PantryPulse through the existing encrypted backend API.

## Requirements

- Android 10/API 29 or newer.
- Samsung Health 6.30.2 or newer.
- Java 17 and Android Studio/Gradle.
- `samsung health sdk/libs/samsung-health-data-api-1.1.0.aar` in the repository root.
- A PantryPulse health bridge pairing payload created from `Settings > Devices`.

Samsung Health Data SDK does not support emulators, so use a physical Android device.

## Build

Open `mobile/android-samsung-health-bridge` in Android Studio and build the `app` module. The Gradle project references the local Samsung AAR from:

```text
../../samsung health sdk/libs/samsung-health-data-api-1.1.0.aar
```

## Sync Flow

1. Create a Samsung Health bridge token in PantryPulse under `Settings > Devices`.
2. Scan the QR code with a trusted QR reader or copy the pairing payload.
3. Paste the pairing payload into the Android bridge and tap `Apply pairing`.
4. Tap `Connect Samsung Health` and approve read permissions.
5. Tap `Sync`.

Manual setup is still available by entering the backend URL, provider ID, and bridge token directly.

The bridge uploads:

- `steps`
- `calories_burned`
- `workout_minutes`
- `sleep_minutes`
- `weight`
- `body_fat_percent`

Samples are sent with `provider_id: samsung_health` to `/api/health/samples`. PantryPulse encrypts the sample payload at rest in backend storage.

Bridge tokens are scoped to health sample writes for a single provider. They cannot be used as normal web session tokens.

## Local Development Notes

For local testing on a physical device, use an HTTPS URL with the computer's LAN hostname or IP address. Android treats `localhost` as the phone itself.

The bridge rejects non-HTTPS backend URLs before saving or syncing because the pairing payload contains a bearer token. Use a certificate trusted by the Android device.
