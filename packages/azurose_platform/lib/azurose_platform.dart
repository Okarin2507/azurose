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

/// Dart face of the platform plugin (WP6.2, WP6.4, WP6.5; WP9.4–WP9.6 on iOS).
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
///
/// On iOS the Swift `AzurosePlatformPlugin` registers the `AVAudioEngine` backend and
/// initializes the engine against `Application Support/Azurose` when the plugin attaches.
/// The iOS helpers below add security-scoped library roots (`UIDocumentPicker` bookmarks +
/// the app's Files-visible `Documents/` folder) and keep every Android method untouched.
class AzurosePlatform {
  static const MethodChannel channel = MethodChannel(channelName);

  /// The platform channel name shared with `AzurosePlatformPlugin.kt` and
  /// `AzurosePlatformPlugin.swift`.
  static const String channelName = 'dev.okarin.azurose/platform';

  /// Starts the media service (which calls the uniffi `engine_init` itself if needed) and
  /// returns true when the Rust engine is running afterwards. Returns null on platforms
  /// where the plugin is absent (desktop tests calling through a stub keep working).
  static Future<bool?> ensureEngine() => _callSoft<bool>('ensureEngine');

  /// Re-gathers the MediaStore/SAF library feed on the Kotlin side, pushes it to the
  /// engine, and rescans through it (WP6.4 review fix 4: every user rescan on Android
  /// must go through here, not a bare engine Rescan, so permission grants and file
  /// changes since start-up are seen). Returns true when a fresh feed is in place.
  static Future<bool?> refreshLibraryFeed() =>
      _callSoft<bool>('refreshLibraryFeed');

  /// The running engine's instance id on the Kotlin side. Log it next to the frb
  /// `instanceId()` value: they must match within the process.
  static Future<int?> engineInstanceId() => _callSoft<int>('engineInstanceId');

  /// Reads the current media and notification permission state without prompting.
  static Future<AndroidPermissions?> checkPermissions() =>
      _permissions('checkPermissions');

  /// Prompts for the missing media and notification permissions (Android 13+), then
  /// reports the resulting state as `{audio, notifications}`.
  static Future<AndroidPermissions?> requestPermissions() =>
      _permissions('requestPermissions');

  /// Reads the host wallpaper / Material You accent colour as `0xRRGGBB` on Android
  /// (API 31+ `system_accent1_500`, API 27–30 `WallpaperManager.getWallpaperColors`),
  /// or null when unavailable or on non-Android platforms.
  static Future<int?> getWallpaperAccentColor() =>
      _callSoft<int>('getWallpaperAccentColor');

  /// Opens the embedded YouTube Music sign-in WebView / WebView2 (WP10.2c / WP8.7) and
  /// resolves to the raw Cookie header once the user signed in, or null when cancelled or
  /// when no platform plugin handles it. Propagates `PlatformException` (e.g.
  /// `webview2_unavailable` on Windows) so the sign-in dialog can show an error while
  /// keeping cookie fallbacks available. The caller hands the header to the engine and
  /// must never log or display it.
  static Future<String?> signInYtm() => _call<String>('signInYtm');

  /// Presents Android's document picker (`ACTION_OPEN_DOCUMENT` with `ACTION_GET_CONTENT`
  /// fallback) for one [kind] (`image`, `playlist`, `history`, `peq`, `audio`), copies the
  /// picked document(s) into app cache preserving filename and extension, and returns those
  /// local paths. Empty when cancelled, null when the plugin is absent; propagates
  /// `PlatformException` (e.g. `picker_busy`, `import_failed`, `picker_unavailable`).
  static Future<List<String>?> pickAndroidDocuments(
    String kind, {
    bool multiple = false,
  }) => _strings('pickAndroidDocuments', <String, Object>{
    'kind': kind,
    'multiple': multiple,
  });

  /// Presents Android's save-document picker (`ACTION_CREATE_DOCUMENT`) with [name] and
  /// [mimeType], sets up a staging relay to copy the finished file into the chosen SAF URI,
  /// and returns the single staging path to write. Empty when cancelled, null when the
  /// plugin is absent; propagates `PlatformException`.
  static Future<List<String>?> pickAndroidExportFile(
    String name, {
    required String mimeType,
  }) => _strings('pickAndroidExportFile', <String, Object>{
    'name': name,
    'mimeType': mimeType,
  });

  /// Presents Android's folder picker (`ACTION_OPEN_DOCUMENT_TREE`), persists its URI
  /// permission grant, and returns the chosen tree URI as a single-element list. Empty when
  /// cancelled, null when the plugin is absent; propagates `PlatformException`.
  static Future<List<String>?> pickAndroidMusicFolder() =>
      _strings('pickAndroidMusicFolder');

  // ---- iOS (WP9.4–WP9.6) --------------------------------------------------------------

  /// Presents `UIDocumentPickerViewController` for folders (multi-select, iOS 15+),
  /// persists a security-scoped bookmark per picked folder under a stable `rootId` and
  /// returns the granted folders as `root:<rootId>` (ADR 0002), which is what the library
  /// stores; the engine already knows where each one is. Returns an empty list when
  /// cancelled, null when the plugin is absent, and propagates `PlatformException` (e.g.
  /// `no_presenter` or `picker_busy`) so the UI can distinguish transient failures and
  /// offer Retry.
  static Future<List<String>?> pickIosMusicFolders() =>
      _strings('pickIosMusicFolders');

  /// Gives up a picked [folder] (`root:<rootId>`) after the user removed it from the
  /// library: deletes its bookmark and ends the access. Propagates `PlatformException`.
  static Future<void> forgetIosMusicFolder(String folder) =>
      _call<void>('forgetIosMusicFolder', <String, Object>{'folder': folder});

  /// Presents the audio file picker (multi-select), moves the picked copies into the app's
  /// `Documents/` folder and returns their paths there. Empty when cancelled, null when the
  /// plugin is absent; propagates `PlatformException` (e.g. `import_failed`).
  static Future<List<String>?> pickIosMusicFiles() =>
      _strings('pickIosMusicFiles');

  /// Presents the document picker for one [kind] of file (`image`, `playlist`, `history` or
  /// `peq`) and returns temporary copies that last until the app quits. Empty when cancelled,
  /// null when the plugin is absent; propagates `PlatformException`.
  static Future<List<String>?> pickIosDocuments(
    String kind, {
    bool multiple = false,
  }) => _strings('pickIosDocuments', <String, Object>{
    'kind': kind,
    'multiple': multiple,
  });

  /// Presents the folder picker for an export and returns the one path to write: [name] in the
  /// picked folder, numbered when it is taken. Access lasts until the next export. Empty when
  /// cancelled, null when the plugin is absent; propagates `PlatformException`.
  static Future<List<String>?> pickIosExportFile(String name) =>
      _strings('pickIosExportFile', <String, Object>{'name': name});

  /// Restores the active security-scoped bookmarks (calling
  /// `startAccessingSecurityScopedResource()` on each) and returns the library folders the
  /// app can read now: `root:documents` (the app's Files-visible `Documents/` folder) plus
  /// `root:<rootId>` for every bookmark that resolved. Returns null when the plugin is
  /// absent and propagates `PlatformException`.
  static Future<List<String>?> iosAccessibleRoots() =>
      _strings('iosAccessibleRoots');

  /// The `root:<rootId>` folders whose saved security-scoped bookmark could not be resolved in
  /// this launch so Settings → Library can warn the user and offer to reconnect them.
  static Future<List<String>?> iosLostRoots() => _strings('iosLostRoots');

  /// Whether the app's Files-visible `Documents/` folder currently contains at least one
  /// scannable audio file. Returns null when the plugin is absent.
  static Future<bool?> iosDocumentsHasAudio() =>
      _callSoft<bool>('iosDocumentsHasAudio');

  /// Reads the iOS import/picker diagnostics log (`azurose-ios-log.txt`), which never contains
  /// file names or paths. Returns null when the plugin is absent.
  static Future<String?> iosDiagnosticsLog() =>
      _callSoft<String>('iosDiagnosticsLog');

  static Future<T?> _callSoft<T>(String method) async {
    try {
      return await channel.invokeMethod<T>(method);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  static Future<T?> _call<T>(
    String method, [
    Map<String, Object>? arguments,
  ]) async {
    try {
      return await channel.invokeMethod<T>(method, arguments);
    } on MissingPluginException {
      return null;
    }
  }

  static Future<List<String>?> _strings(
    String method, [
    Map<String, Object>? arguments,
  ]) async {
    final Object? raw = await _call<Object?>(method, arguments);
    if (raw is! List) {
      return null;
    }
    return raw.whereType<String>().toList(growable: false);
  }

  static Future<AndroidPermissions?> _permissions(String method) async {
    final Object? raw = await _callSoft<Object?>(method);
    return AndroidPermissions.fromMap(raw);
  }
}
