buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        // AGP 9.x built-in Kotlin: the Kotlin Gradle plugin on the classpath is what
        // switches it on (no kotlin-android plugin id, which AGP 9 rejects).
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.21")
    }
}

plugins {
    id("com.android.library")
}

android {
    // Library namespace only (R class); the app's applicationId is untouched — this plugin
    // merges its service/provider/activity declarations into the app manifest as-is.
    namespace = "dev.okarin.azurose.platform"
    ndkVersion = "28.2.13676358"
    // AndroidX/Media3 2026 releases require compileSdk >= 37.1 (same pin as the legacy app).
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        minSdk = 28
        consumerProguardFiles("consumer-rules.pro")
        // Only English resources ship (the app's policy, carried from the legacy app).
        @Suppress("DEPRECATION")
        resourceConfigurations += "en"
        ndk {
            // libazurose_bridge is built for these ABIs by cargo-ndk (see
            // tools/android/generate-uniffi-bindings.sh); the app build splits by ABI.
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        resources {
            // Version markers and the coroutines agent blob are dead weight in the APK
            // (carried from the legacy app build).
            excludes += setOf("META-INF/*.version")
        }
    }

    testOptions {
        unitTests {
            // JVM tests exercise pure logic (browse ids, DSP math); Android stubs must not
            // throw for incidental Log/Context calls on those paths.
            isReturnDefaultValues = true
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

dependencies {
    // Versions match the frozen Compose 1.0.1 app (legacy/android gradle catalog) so the
    // ported playback code runs against the exact Media3 it was written for.
    implementation("androidx.core:core-ktx:1.19.1")
    implementation("androidx.media3:media3-exoplayer:1.11.1")
    implementation("androidx.media3:media3-datasource-okhttp:1.11.1")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    implementation("androidx.media3:media3-session:1.11.1")
    // UniFFI-generated Kotlin loads the native library through JNA.
    implementation("net.java.dev.jna:jna:5.19.1@aar")

    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
}

// Standalone compile classpath for the Flutter embedding: only when FLUTTER_ROOT points at
// an SDK (this directory's own `./gradlew`), never needed in app builds (the Flutter tool
// puts the embedding on plugin classpaths itself). Compile-only: never packaged.
val flutterRoot = System.getenv("FLUTTER_ROOT")
if (flutterRoot != null) {
    val engineStamp = file("$flutterRoot/bin/cache/engine.stamp")
    if (engineStamp.exists()) {
        val engineVersion = engineStamp.readText().trim()
        dependencies {
            compileOnly("io.flutter:flutter_embedding_release:1.0.0-$engineVersion")
            // Unit tests construct the plugin and its Activity/MethodChannel fakes.
            testImplementation("io.flutter:flutter_embedding_release:1.0.0-$engineVersion")
        }
    }
}
