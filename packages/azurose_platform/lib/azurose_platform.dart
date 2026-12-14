import 'package:flutter/services.dart';

/// Dart face of the Android platform plugin (WP6.2).
///
/// The plugin does the engine-heavy work natively: `AzurosePlatformPlugin` (Kotlin)
/// registers the mobile playback backend with the Rust engine the moment the Flutter
/// engine attaches — before Dart's first bridge `init` — so the service and the UI always
/// share the one engine (D-12). Dart only needs this channel to make sure the media
/// service is running before it initializes the bridge:
///
/// ```dart
/// await AzurosePlatform.ensureEngine();
/// await RustLib.init(); // frb init adopts the registered backend
/// ```
class AzurosePlatform {
  static const MethodChannel _channel = MethodChannel(
    'dev.okarin.azurose/platform',
  );

  /// Starts the media service (which calls the uniffi `engine_init` itself if needed) and
  /// returns true when the Rust engine is running afterwards. Returns null on platforms
  /// where the plugin is absent (desktop tests calling through a stub keep working).
  static Future<bool?> ensureEngine() {
    return _channel.invokeMethod<bool>('ensureEngine');
  }

  /// Re-gathers the MediaStore/SAF library feed on the Kotlin side, pushes it to the
  /// engine, and rescans through it (WP6.4 review fix 4: every user rescan on Android
  /// must go through here, not a bare engine Rescan, so permission grants and file
  /// changes since start-up are seen). Returns true when a fresh feed is in place.
  static Future<bool?> refreshLibraryFeed() {
    return _channel.invokeMethod<bool>('refreshLibraryFeed');
  }

  /// The running engine's instance id on the Kotlin side. Log it next to the frb
  /// `instanceId()` value: they must match within the process.
  static Future<int?> engineInstanceId() {
    return _channel.invokeMethod<int>('engineInstanceId');
  }
}
