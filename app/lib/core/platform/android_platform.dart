/// Dart face of the Android platform method channel (WP6.5).
///
/// Mirrors `packages/azurose_platform/lib/azurose_platform.dart` without importing the
/// plugin package (the Android scaffold wires the plugin into the app in a later step).
/// Every call is soft: a desktop host or a test without the channel gets `null`, exactly
/// like a missing plugin, so Linux behavior never changes.
library;

import 'package:flutter/services.dart';

/// Channel shared with `AzurosePlatformPlugin.kt`.
const String androidPlatformChannelName = 'dev.okarin.azurose/platform';

/// The runtime permission state reported by the Android plugin.
final class AndroidPermissions {
  const AndroidPermissions({required this.audio, required this.notifications});

  /// MediaStore audio access (`READ_MEDIA_AUDIO` / legacy storage permission).
  final bool audio;

  /// Notification permission (`POST_NOTIFICATIONS`, always true before API 33).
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
}

/// Small typed wrapper over the platform channel.
abstract final class AndroidPlatform {
  static const MethodChannel channel = MethodChannel(
    androidPlatformChannelName,
  );

  /// Starts the media service / engine; null when the plugin is absent.
  static Future<bool?> ensureEngine() => _bool('ensureEngine');

  /// Re-gathers the MediaStore/SAF feed, pushes it and rescans on Android.
  static Future<bool?> refreshLibraryFeed() => _bool('refreshLibraryFeed');

  /// The running native engine instance id, for the attach log.
  static Future<int?> engineInstanceId() async {
    try {
      return await channel.invokeMethod<int>('engineInstanceId');
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  /// Reads the current media / notification permission state.
  static Future<AndroidPermissions?> checkPermissions() =>
      _permissions('checkPermissions');

  /// Requests the missing media / notification permissions.
  static Future<AndroidPermissions?> requestPermissions() =>
      _permissions('requestPermissions');

  static Future<AndroidPermissions?> _permissions(String method) async {
    try {
      final Object? raw = await channel.invokeMethod<Object?>(method);
      return AndroidPermissions.fromMap(raw);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  static Future<bool?> _bool(String method) async {
    try {
      return await channel.invokeMethod<bool>(method);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }
}
