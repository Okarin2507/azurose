import com.android.build.api.variant.FilterConfiguration

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// WP6.9: the Android platform scaffold plus the signing and versionCode semantics
// carried over unchanged from the frozen Compose app (legacy/android):
// - release signing is configured only when all four AZUROSE_KEYSTORE_* /
//   AZUROSE_KEY_* environment variables are set (CI provides them from the
//   ANDROID_* secrets on trusted events only); otherwise the release build is
//   unsigned and CI builds the debug variant instead.
// - with `--split-per-abi` (the `split-per-abi` Gradle property Flutter sets),
//   every APK of one release gets a distinct versionCode `base * 10 + offset`
//   (universal < x86_64 < arm64-v8a, plan §10.2), overriding Flutter's own
//   per-ABI * 1000 scheme. The base comes from `-PversionCode` when given,
//   else from pubspec.yaml via flutter.versionCode.
// providers.environmentVariable (not System.getenv) so Gradle tracks the values
// as configuration-cache inputs.
val splitPerAbi = providers.gradleProperty("split-per-abi").map { it.toBoolean() }.getOrElse(false)
val releaseVersionCode = providers.gradleProperty("versionCode").map { it.toInt() }.getOrElse(flutter.versionCode)

fun envOrNull(name: String): String? = providers.environmentVariable(name).orNull?.takeIf { it.isNotBlank() }

val ksPath = envOrNull("AZUROSE_KEYSTORE_PATH")?.let(::file)?.takeIf { it.isFile }
val ksPass = envOrNull("AZUROSE_KEYSTORE_PASSWORD")
val ksAlias = envOrNull("AZUROSE_KEY_ALIAS")
val ksKeyPass = envOrNull("AZUROSE_KEY_PASSWORD")
val hasReleaseSigning = ksPath != null && ksPass != null && ksAlias != null && ksKeyPass != null

base {
    archivesName.set("azurose")
}

android {
    namespace = "dev.okarin.azurose"
    // AndroidX/Media3 2026 releases require compileSdk >= 37.1 (same pin as the
    // legacy app and packages/azurose_platform); targetSdk stays at Flutter's.
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    // Flutter's default NDK pin is the one packages/azurose_platform builds with.
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "dev.okarin.azurose"
        // packages/azurose_platform requires 28 (as did the legacy app).
        minSdk = 28
        targetSdk = flutter.targetSdkVersion
        versionCode = releaseVersionCode
        versionName = flutter.versionName
        if (!splitPerAbi) {
            ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        }
    }

    // The app only ships English strings; drop the library locales AndroidX would add.
    androidResources {
        localeFilters += "en"
    }

    splits {
        abi {
            isEnable = splitPerAbi
            reset()
            include("arm64-v8a", "x86_64")
            isUniversalApk = true
        }
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = ksPath
                storePassword = ksPass
                keyAlias = ksAlias
                keyPassword = ksKeyPass
            }
        }
    }

    buildTypes {
        debug {
            // Installs beside a release build (different id and signing key): testing a debug build
            // never needs the release uninstalled, so the user's library data survives.
            applicationIdSuffix = ".dev"
            versionNameSuffix = "-dev"
        }
        release {
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
            // libazurose_bridge.so exists only for arm64-v8a and x86_64; the universal split APK must not
            // carry natives for ABIs the app cannot run on (abiFilters is off with splits).
            excludes += setOf("lib/armeabi/**", "lib/armeabi-v7a/**", "lib/x86/**", "lib/mips/**", "lib/mips64/**")
        }
        resources {
            // Version markers and the coroutines agent blob are dead weight in the APK
            // (carried from the legacy app build).
            excludes += setOf("DebugProbesKt.bin", "META-INF/*.version")
        }
    }
}

// Multi-APK versionCode scheme (plan §10.2): every APK of one release gets a distinct,
// store-ordered code of `base * 10 + offset` (universal < x86_64 < arm64-v8a), so a
// device-specific split always outranks the universal APK. An onVariants block in the
// app build script runs after Flutter's own split-per-abi versionCode assignment, so
// this value wins. Non-split builds keep the exact base code.
androidComponents {
    onVariants { variant ->
        if (!splitPerAbi) return@onVariants
        val abiVersionOffsets = mapOf("x86_64" to 1, "arm64-v8a" to 2)
        variant.outputs.forEach { output ->
            val abi = output.filters
                .firstOrNull { it.filterType == FilterConfiguration.FilterType.ABI }
                ?.identifier
            output.versionCode.set(releaseVersionCode * 10 + (abiVersionOffsets[abi] ?: 0))
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
