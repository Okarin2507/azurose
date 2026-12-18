/// The app's typed facade over the Android platform plugin (WP6.5).
///
/// Delegates to `package:azurose_platform` (the plugin package wired into the app in
/// `pubspec.yaml`) instead of duplicating the raw method channel calls. Every call is
/// soft: a desktop host or a test without the channel gets `null`, exactly like a
/// missing plugin, so Linux behavior never changes.
library;

import 'package:azurose_platform/azurose_platform.dart';
import 'package:flutter/services.dart';

export 'package:azurose_platform/azurose_platform.dart'
    show AndroidPermissions, AzurosePlatform;

/// Channel shared with `AzurosePlatformPlugin.kt`.
const String androidPlatformChannelName = AzurosePlatform.channelName;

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

  /// Runs the embedded YouTube Music sign-in WebView; null when cancelled or absent.
  static Future<String?> signInYtm() => AzurosePlatform.signInYtm();
}
