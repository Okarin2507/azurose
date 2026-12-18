import 'package:flutter/services.dart';

/// The runtime permission state reported by the Android plugin (`AppPermissions.kt`).
class AndroidPermissions {
  const AndroidPermissions({required this.audio, required this.notifications});

  /// MediaStore audio access (the library feed needs this).
  final bool audio;

  /// Notification permission (`POST_NOTIFICATIONS`; always true before Android 13).
  final bool notifications;

  static AndroidPermissions? fromMap(Object? raw) {
    if (raw is! Map<Object?, Object?>) {
      return null;
    }
    return AndroidPermissions(
      audio: raw['audio'] == true,
      notifications: raw['notifications'] == true,
    );
  }

  @override
  String toString() =>
      'AndroidPermissions(audio: $audio, notifications: $notifications)';
}

/// Dart face of the Android platform plugin (WP6.2, WP6.4, WP6.5).
///
/// The plugin does the engine-heavy work natively: `AzurosePlatformPlugin` (Kotlin)
/// registers the mobile playback backend with the Rust engine the moment the Flutter
/// engine attaches — before Dart's first bridge `init` — so the service and the UI always
/// share the one engine (D-12). Dart only needs this channel to make sure the media
/// service is running before it initializes the bridge, and for the Android runtime
/// media/notification permissions and feed refreshes (WP6.5).
///
/// ```dart
/// await AzurosePlatform.ensureEngine();
/// await RustLib.init(); // frb init adopts the registered backend
/// ```
class AzurosePlatform {
  static const MethodChannel channel = MethodChannel(channelName);

  /// The platform channel name shared with `AzurosePlatformPlugin.kt`.
  static const String channelName = 'dev.okarin.azurose/platform';

  /// Starts the media service (which calls the uniffi `engine_init` itself if needed) and
  /// returns true when the Rust engine is running afterwards. Returns null on platforms
  /// where the plugin is absent (desktop tests calling through a stub keep working).
  static Future<bool?> ensureEngine() => _call<bool>('ensureEngine');

  /// Re-gathers the MediaStore/SAF library feed on the Kotlin side, pushes it to the
  /// engine, and rescans through it (WP6.4 review fix 4: every user rescan on Android
  /// must go through here, not a bare engine Rescan, so permission grants and file
  /// changes since start-up are seen). Returns true when a fresh feed is in place.
  static Future<bool?> refreshLibraryFeed() =>
      _call<bool>('refreshLibraryFeed');

  /// The running engine's instance id on the Kotlin side. Log it next to the frb
  /// `instanceId()` value: they must match within the process.
  static Future<int?> engineInstanceId() => _call<int>('engineInstanceId');

  /// Reads the current media and notification permission state without prompting.
  static Future<AndroidPermissions?> checkPermissions() =>
      _permissions('checkPermissions');

  /// Prompts for the missing media and notification permissions (Android 13+), then
  /// reports the resulting state as `{audio, notifications}`.
  static Future<AndroidPermissions?> requestPermissions() =>
      _permissions('requestPermissions');

  /// Opens the embedded YouTube Music sign-in WebView (WP10.2c) and resolves to the raw
  /// Cookie header once the user signed in, or null when cancelled / unavailable. The
  /// caller hands the header to the engine and must never log or display it.
  static Future<String?> signInYtm() => _call<String>('signInYtm');

  static Future<T?> _call<T>(String method) async {
    try {
      return await channel.invokeMethod<T>(method);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  static Future<AndroidPermissions?> _permissions(String method) async {
    final Object? raw = await _call<Object?>(method);
    return AndroidPermissions.fromMap(raw);
  }
}
