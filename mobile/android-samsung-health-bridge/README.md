# PantryPulse Samsung Health Bridge

This Android bridge reads Samsung Health data on the user's phone and uploads daily health samples to PantryPulse through the existing encrypted backend API.

## Requirements

- Android 10/API 29 or newer.
- Samsung Health 6.30.2 or newer.
- Java 17 and Android Studio/Gradle.
- `samsung health sdk/libs/samsung-health-data-api-1.1.0.aar` in the repository root.
- A PantryPulse bearer token for the user whose data is being synced.

Samsung Health Data SDK does not support emulators, so use a physical Android device.

## Build

Open `mobile/android-samsung-health-bridge` in Android Studio and build the `app` module. The Gradle project references the local Samsung AAR from:

```text
../../samsung health sdk/libs/samsung-health-data-api-1.1.0.aar
```

## Sync Flow

1. Enter the PantryPulse backend URL.
2. Paste a PantryPulse bearer token.
3. Tap `Connect Samsung Health` and approve read permissions.
4. Tap `Sync`.

The bridge uploads:

- `steps`
- `calories_burned`
- `workout_minutes`
- `sleep_minutes`
- `weight`
- `body_fat_percent`

Samples are sent with `provider_id: samsung_health` to `/api/health/samples`. PantryPulse encrypts the sample payload at rest in backend storage.

## Local Development Notes

For local testing on a physical device, use the computer's LAN hostname or IP address. Android treats `localhost` as the phone itself.

The debug manifest allows cleartext HTTP for local development. Production deployments should use HTTPS with a certificate trusted by the Android device.
