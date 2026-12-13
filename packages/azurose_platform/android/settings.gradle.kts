// Standalone settings for running this plugin's unit tests on its own
// (`./gradlew testDebugUnitTest` in this directory). When the Flutter app includes the
// plugin, the app's settings govern instead and this file is ignored, so the plugin
// versions are declared here and applied version-less in build.gradle.kts.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

plugins {
    // Version source for standalone builds only (ignored when the app includes this
    // project). AGP 9.x carries built-in Kotlin support: the Kotlin Gradle plugin goes
    // on build.gradle.kts's buildscript classpath, and no kotlin-android id is applied.
    id("com.android.library") version "9.5.2" apply false
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        // Flutter embedding (compile-only, standalone builds; see build.gradle.kts).
        maven { url = uri("https://storage.googleapis.com/download.flutter.io") }
    }
}

rootProject.name = "azurose_platform"
