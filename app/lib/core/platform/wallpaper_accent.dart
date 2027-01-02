/// Extracts a `0xRRGGBB` Material seed from the host's wallpaper / dynamic color:
///
/// * **Android:** Material You (`android.R.color.system_accent1_500`, API 31+)
///   or `WallpaperManager.getWallpaperColors()` primary color (API 27–30) via
///   [AndroidPlatform.getWallpaperAccentColor].
/// * **Linux:** Locates the active wallpaper image file (`linux_wallpaper.dart`)
///   and feeds it to Rust's [Bridge.imageSeed] extractor, falling back to the
///   XDG Desktop Portal `org.freedesktop.appearance.accent-color` setting when no
///   image file is readable.
/// * **Windows:** Queries `SPI_GETDESKWALLPAPER` via the runner's
///   `azurose/window` channel and feeds the image path to [Bridge.imageSeed],
///   falling back to `HKCU\Software\Microsoft\Windows\DWM\AccentColor` (D-34 #5).
/// * **iOS / other hosts:** Returns null (the theme falls back to the default
///   Azurose accent).
library;

import 'dart:async';
import 'dart:io';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/linux_wallpaper.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

export 'package:azurose/core/platform/linux_wallpaper.dart';

/// Async resolver returning a `0xRRGGBB` wallpaper seed, or null if unavailable.
typedef WallpaperAccentResolver = Future<int?> Function();

/// The resolved wallpaper accent state.
///
/// [resolved] is `false` until the first lookup completes so switching from
/// Cover to Wallpaper can hold the previous seed briefly instead of flashing
/// the default orange seed mid-lookup.
final class WallpaperAccentState {
  const WallpaperAccentState({this.seed, this.resolved = false});

  final int? seed;
  final bool resolved;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WallpaperAccentState &&
          seed == other.seed &&
          resolved == other.resolved;

  @override
  int get hashCode => Object.hash(seed, resolved);
}

/// Provider for the resolver function; overridden in widget/unit tests.
final wallpaperAccentResolverProvider = Provider<WallpaperAccentResolver>((
  Ref ref,
) {
  final Bridge bridge = ref.watch(bridgeProvider);
  return () => resolvePlatformWallpaperAccent(bridge: bridge);
}, name: 'wallpaperAccentResolver');

/// Cached wallpaper seed, resolved lazily when Wallpaper theming is active
/// and refreshed on app resume.
final class WallpaperAccentController extends Notifier<WallpaperAccentState> {
  bool _disposed = false;
  bool _active = false;
  int _requestId = 0;

  @override
  WallpaperAccentState build() {
    ref.onDispose(() => _disposed = true);
    return const WallpaperAccentState();
  }

  /// Marks whether Wallpaper theming is currently selected; triggers an initial
  /// resolve when activated.
  void setActive(bool active) {
    final bool wasActive = _active;
    _active = active;
    if (active && (!wasActive || !state.resolved)) {
      unawaited(refresh());
    }
  }

  /// Re-reads the wallpaper accent if Wallpaper theming is currently active.
  void refreshIfActive() {
    if (_active) {
      unawaited(refresh());
    }
  }

  /// Resolves the host wallpaper accent and updates [state].
  Future<void> refresh() async {
    final int id = ++_requestId;
    try {
      final int? resolved = await ref.read(wallpaperAccentResolverProvider)();
      if (_disposed || id != _requestId) {
        return;
      }
      final WallpaperAccentState next = WallpaperAccentState(
        seed: resolved == null ? null : (resolved & 0x00FFFFFF),
        resolved: true,
      );
      if (next != state) {
        state = next;
      }
    } on Object catch (error) {
      debugPrint('WallpaperAccentController.refresh failed: $error');
      if (!_disposed && id == _requestId && !state.resolved) {
        state = const WallpaperAccentState(resolved: true);
      }
    }
  }
}

/// The resolved wallpaper accent state.
final wallpaperAccentProvider =
    NotifierProvider<WallpaperAccentController, WallpaperAccentState>(
      WallpaperAccentController.new,
      name: 'wallpaperAccent',
    );

/// Resolves the current platform's wallpaper accent (`0xRRGGBB`).
Future<int?> resolvePlatformWallpaperAccent({required Bridge bridge}) async {
  // Never shell out to desktop utilities during `flutter test`.
  if (Platform.environment.containsKey('FLUTTER_TEST')) {
    return null;
  }
  if (Platform.isAndroid) {
    return AndroidPlatform.getWallpaperAccentColor();
  }
  if (Platform.isLinux) {
    final String? path = await findLinuxWallpaperPath();
    if (path != null) {
      final int? fromImage = await bridge.imageSeed(path);
      if (fromImage != null) {
        return fromImage & 0x00FFFFFF;
      }
    }
    return readLinuxPortalAccentColor();
  }
  if (Platform.isWindows) {
    return resolveWindowsWallpaperAccent(bridge: bridge);
  }
  // iOS and unsupported hosts fall back cleanly to the default accent.
  return null;
}

/// Resolves the Windows desktop wallpaper seed (`SPI_GETDESKWALLPAPER` →
/// [Bridge.imageSeed]) with a `DWM\AccentColor` Registry fallback via the
/// runner's `azurose/window` channel (D-34 #5).
Future<int?> resolveWindowsWallpaperAccent({
  required Bridge bridge,
  MethodChannel channel = const MethodChannel('azurose/window'),
}) async {
  try {
    final Map<String, Object?>? info = await channel
        .invokeMapMethod<String, Object?>('getWallpaperInfo');
    if (info == null) {
      return null;
    }
    final Object? rawPath = info['path'];
    if (rawPath is String && rawPath.isNotEmpty) {
      try {
        final int? fromImage = await bridge.imageSeed(rawPath);
        if (fromImage != null) {
          return fromImage & 0x00FFFFFF;
        }
      } on Object catch (error) {
        debugPrint('resolveWindowsWallpaperAccent imageSeed failed: $error');
      }
    }
    final Object? rawAccent = info['accentRgb'];
    if (rawAccent is int) {
      return rawAccent & 0x00FFFFFF;
    }
  } on MissingPluginException {
    return null;
  } on PlatformException catch (error) {
    debugPrint('resolveWindowsWallpaperAccent failed: $error');
  }
  return null;
}
