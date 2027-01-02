# Azurose Android R8 / ProGuard keep rules.
# Plugin-specific JNA / UniFFI / AzurosePlatformPlugin rules are merged automatically
# from packages/azurose_platform/android/consumer-rules.pro.

# Keep Flutter wrapper and manifest-declared entry points.
-keep class dev.okarin.azurose.MainActivity { *; }
-keep class dev.okarin.azurose.playback.AzuroseMediaService { *; }
-keep class dev.okarin.azurose.playback.CoverProvider { *; }
-keep class io.flutter.app.** { *; }
-keep class io.flutter.plugin.** { *; }
-keep class io.flutter.util.** { *; }
-keep class io.flutter.view.** { *; }
-keep class io.flutter.embedding.** { *; }
-keep class io.flutter.plugins.** { *; }
# Flutter's optional Play Store deferred components reference play.core classes we do not ship.
-dontwarn com.google.android.play.core.**

# Keep Media3 / ExoPlayer / OkHttp reflective hooks.
-keep class androidx.media3.** { *; }
-dontwarn androidx.media3.**
-dontwarn okhttp3.**
-dontwarn okio.**
-dontwarn javax.annotation.**
-dontwarn org.conscrypt.**
-dontwarn org.bouncycastle.**
-dontwarn org.openjsse.**
