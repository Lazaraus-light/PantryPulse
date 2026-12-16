# PantryPulse for Android

Related documentation: [Project README](../../README.md), [API](../../API.md), [Architecture](../../ARCHITECTURE.md), [Security](../../SECURITY.md), [Deployment](../../DEPLOYMENT.md).

The Android app is the PantryPulse web app in a native shell, plus built-in health sync from Health Connect. Health Connect is where Samsung Health, Google Fit, Fitbit, Garmin Connect, Withings and others share their data on Android, so one app covers them all.

## For users

1. Download `PantryPulse-<version>.apk` from the [latest release](https://github.com/lazaraus-light/PantryPulse/releases/latest) and open it. Android asks once to allow installing apps from your browser.
2. Choose **Use PantryPulse online** (the invite-only public instance), or enter your home server's address, for example `192.168.1.50`.
3. For a home server, the app shows a security code and asks you to trust it. The same code is printed by `docker compose logs init` on the server. The app remembers the server's key and refuses to connect if it changes.
4. Sign in, then go to **Settings › Devices › This phone** and tap **Turn on health sync**. Choose what PantryPulse may read in Health Connect.

The app syncs when you open it, and every few hours in the background if Health Connect allows background reads (Android 14 and newer). The first sync covers the last 14 days. Home-server users only sync while the phone is on the same network as the server; Health Connect keeps the data until then.

## What is synced

| Health Connect data | PantryPulse sample | Notes |
| --- | --- | --- |
| Steps | `steps` | Daily total. Today's total is updated on every sync. |
| Active calories burned | `calories_burned` | Daily total, kcal |
| Exercise sessions | `workout_minutes` | Daily total |
| Sleep sessions | `sleep_minutes` | Per session minus awake time, filed under the day you woke up |
| Weight | `weight` | Every measurement, kg |
| Body fat | `body_fat_percent` | Every measurement |

Samples are uploaded to `/api/health/samples` with `provider_id: health_connect` and `replace_existing: true`, so re-syncing never creates duplicates and running daily totals are replaced in place. Each upload carries a SHA-256 hash in the `Content-Digest` header, which the server checks before it stores the sample. The app uses a bridge token that can only write health samples for this provider. It is created by the web app when you turn on sync, and it is stored encrypted with an Android Keystore key.

## How the app works

- **Server choice:** `SetupActivity` normalizes the address to an `https://` origin and checks `/api/health/live`. Servers with a normally trusted certificate need nothing else. For a self-signed home server, the app records the SHA-256 of the certificate's public key (SPKI pin) after you confirm it. The WebView and the sync client then accept only that key. The server keeps its key when it renews the certificate, so the pin stays valid.
- **TLS:** `ServerHttp` uses the bundled Conscrypt library instead of Android's TLS, because only Conscrypt offers post-quantum key exchange. See [Data In Motion](../../SECURITY.md#data-in-motion).
- **Web app:** `MainActivity` loads the server's web app. Links to other sites open in the browser. Camera access (barcode scanning), photo capture (nutrition labels) and file pickers are wired to Android. Account export is saved through Android's file picker.
- **Bridge:** the app injects `window.PantryPulseAndroid` with `WebViewCompat.addWebMessageListener`, restricted to the server's origin. The web app's `services/androidApp.ts` uses it for the **This phone** panel: status, turn sync on or off, sync now, Health Connect permissions, change server, save file.
- **Background sync:** `SyncWorker` (WorkManager) runs every 6 hours with network access.

## Build

Requirements: JDK 17. The Gradle wrapper downloads Gradle and the Android Gradle plugin, and AGP installs the Android SDK 36 platform if `ANDROID_HOME` points at an SDK with accepted licenses. Android Studio works too.

```sh
cd mobile/android
./gradlew testHealthconnectDebugUnitTest assembleHealthconnectDebug
# app/build/outputs/apk/healthconnect/debug/app-healthconnect-debug.apk
```

### Release signing

Release APKs must always be signed with the same key, or Android refuses to install updates over an existing install. Create the key once and keep a backup:

```sh
keytool -genkeypair -v -keystore pantrypulse-release.jks -alias pantrypulse \
  -keyalg RSA -keysize 4096 -validity 10000
base64 -i pantrypulse-release.jks | tr -d '\n'   # value for ANDROID_KEYSTORE_BASE64
```

Add these secrets to the GitHub repository that runs the release workflow: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`. Pushing a `v*` tag then attaches `PantryPulse-<version>.apk` to the GitHub Release. Without the secrets, the release is published without an APK and the workflow shows a warning.

For a local signed build, set `PANTRYPULSE_KEYSTORE_FILE`, `PANTRYPULSE_KEYSTORE_PASSWORD`, `PANTRYPULSE_KEY_ALIAS` and `PANTRYPULSE_KEY_PASSWORD`, then run `./gradlew assembleHealthconnectRelease`.

## Samsung Health developer flavor

The `samsung` flavor reads Samsung Health directly through the Samsung Health Data SDK instead of Health Connect. It is for development only: without Samsung partner approval, the SDK only works with Samsung Health's developer mode turned on, and the SDK is proprietary, so it is not in this repository.

1. Download the Samsung Health Data SDK from the Samsung Developer site.
2. Copy `samsung-health-data-api-1.1.0.aar` (and its bundled open source notice) into `mobile/android/libs/`. The folder is gitignored.
3. Build with `./gradlew assembleSamsungDebug`. It installs next to the normal app (`app.pantrypulse.samsung`) and uploads with `provider_id: samsung_health`.

The Samsung SDK does not support emulators, so use a physical device with developer mode enabled in Samsung Health.
