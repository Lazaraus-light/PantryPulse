pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        flatDir {
            dirs(file("../../samsung health sdk/libs"))
        }
    }
}

rootProject.name = "PantryPulseSamsungHealthBridge"
include(":app")
