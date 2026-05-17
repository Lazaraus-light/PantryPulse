plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.pantrypulse.samsunghealthbridge"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.pantrypulse.samsunghealthbridge"
        minSdk = 29
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation(name = "samsung-health-data-api-1.1.0", ext = "aar")
}
