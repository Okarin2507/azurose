/// The app's typed facade over the shared platform channel (`dev.okarin.azurose/platform`).
///
/// Delegates to `package:azurose_platform` instead of duplicating raw method channel
/// calls. Most calls are soft (`null` when the plugin is absent); pickers and
/// `signInYtm` propagate `PlatformException` so the UI can surface actionable errors
/// while keeping Linux behavior unchanged.
library;

import 'package:azurose_platform/azurose_platform.dart';
import 'package:flutter/services.dart';

export 'package:azurose_platform/azurose_platform.dart'
    show AndroidPermissions, AzurosePlatform;

/// What a document is picked for on Android; the Kotlin plugin maps it to MIME filters
/// and OEM-safe fallbacks.
enum AndroidDocumentKind { image, playlist, history, peq, audio }

/// Small typed wrapper over the platform channel.
abstract final class AndroidPlatform {
  static const MethodChannel channel = AzurosePlatform.channel;

  /// Starts the media service / engine; null when the plugin is absent.
  static Future<bool?> ensureEngine() => AzurosePlatform.ensureEngine();

  /// Re-gathers the MediaStore/SAF feed, pushes it and rescans on Android.
  static Future<bool?> refreshLibraryFeed() =>
      AzurosePlatform.refreshLibraryFeed();

  /// The running native engine instance id, for the attach log.
  static Future<int?> engineInstanceId() => AzurosePlatform.engineInstanceId();

  /// Reads the current media / notification permission state.
  static Future<AndroidPermissions?> checkPermissions() =>
      AzurosePlatform.checkPermissions();

  /// Requests the missing media / notification permissions.
  static Future<AndroidPermissions?> requestPermissions() =>
      AzurosePlatform.requestPermissions();

  /// Reads Android's wallpaper / Material You accent colour (`0xRRGGBB`), or null.
  static Future<int?> getWallpaperAccentColor() =>
      AzurosePlatform.getWallpaperAccentColor();

  /// Runs the embedded YouTube Music sign-in WebView; null when cancelled or absent.
  static Future<String?> signInYtm() => AzurosePlatform.signInYtm();

  /// Opens the Android document picker and returns local staged copies of the picked
  /// files; null when the plugin is absent, empty when cancelled.
  static Future<List<String>?> pickAndroidDocuments(
    AndroidDocumentKind kind, {
    bool multiple = false,
  }) => AzurosePlatform.pickAndroidDocuments(kind.name, multiple: multiple);

  /// Opens the Android create-document picker and returns a staging path that relays into
  /// the chosen SAF URI once written; null when the plugin is absent, empty when cancelled.
  static Future<List<String>?> pickAndroidExportFile(
    String name, {
    required String mimeType,
  }) => AzurosePlatform.pickAndroidExportFile(name, mimeType: mimeType);

  /// Opens the Android SAF folder picker (`ACTION_OPEN_DOCUMENT_TREE`); null when the
  /// plugin is absent, empty when cancelled.
  static Future<List<String>?> pickAndroidMusicFolder() =>
      AzurosePlatform.pickAndroidMusicFolder();

  /// Whether a pick failed only because another document picker is already open.
  static bool isPickerBusy(Object error) =>
      error is PlatformException && error.code == 'picker_busy';

  /// The native picker error code when [error] is a [PlatformException], or null otherwise.
  static String? pickerErrorCode(Object error) =>
      error is PlatformException && error.code.isNotEmpty ? error.code : null;
}
