import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
}

// Release builds get these from the release workflow; local builds use dev values.
val appVersionName = providers.environmentVariable("PANTRYPULSE_VERSION_NAME").orElse("0.0.0-dev")
val appVersionCode = providers.environmentVariable("PANTRYPULSE_VERSION_CODE").map(String::toInt).orElse(1)
val keystoreFile = providers.environmentVariable("PANTRYPULSE_KEYSTORE_FILE")

android {
    namespace = "app.pantrypulse"
    compileSdk = 37

    defaultConfig {
        applicationId = "app.pantrypulse"
        minSdk = 29
        targetSdk = 36
        versionCode = appVersionCode.get()
        versionName = appVersionName.get()
        buildConfigField("String", "PUBLIC_SERVER_URL", "\"https://pantrypulse.gramzon.no\"")
    }

    buildFeatures {
        buildConfig = true
    }

    flavorDimensions += "health"
    productFlavors {
        create("healthconnect") {
            dimension = "health"
            isDefault = true
        }
        // Developer-only build that reads Samsung Health directly. Needs the
        // Samsung Health Data SDK AAR in ../libs and Samsung Health developer mode.
        create("samsung") {
            dimension = "health"
            applicationIdSuffix = ".samsung"
            versionNameSuffix = "-samsung"
        }
    }

    signingConfigs {
        if (keystoreFile.isPresent) {
            create("release") {
                storeFile = file(keystoreFile.get())
                storePassword = providers.environmentVariable("PANTRYPULSE_KEYSTORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("PANTRYPULSE_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("PANTRYPULSE_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release")
        }
    }

    packaging {
        // Compress Conscrypt's libraries: people download the APK directly.
        jniLibs.useLegacyPackaging = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.19.1")
    implementation("androidx.appcompat:appcompat:1.8.0")
    implementation("androidx.activity:activity-ktx:1.13.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.11.1")
    implementation("androidx.webkit:webkit:1.18.0")
    implementation("androidx.work:work-runtime-ktx:2.12.0")
    implementation("com.google.android.material:material:1.14.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")

    // TLS with post-quantum key exchange. Keep it current: TLS fixes for the
    // app's own connections come from here, not from Android updates.
    implementation("org.conscrypt:conscrypt-android:2.10.0")

    "healthconnectImplementation"("androidx.health.connect:connect-client:1.1.0")
    // Proprietary Samsung Health Data SDK, gitignored; see README.md.
    "samsungImplementation"(files(rootProject.file("libs/samsung-health-data-api-1.1.0.aar")))

    testImplementation("junit:junit:4.13.2")
    // The same library for the computer that runs the tests.
    testImplementation("org.conscrypt:conscrypt-openjdk-uber:2.10.0")
}

configurations.matching { it.name.endsWith("UnitTestRuntimeClasspath") }.configureEach {
    exclude(group = "org.conscrypt", module = "conscrypt-android")
}
