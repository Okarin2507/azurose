/// Capability queries: which controls and groups a platform gets (§3.8 `core/platform`,
/// UX_SPEC §2.7).
///
/// Destinations never change with capabilities; individual controls do, and a hidden control also
/// disappears from settings search. P4 only needs the host OS and the desktop-only answers; the
/// feature gates (`BackendCaps`) arrive with P5/P6. WP9.7 adds the iOS answers (the AVFoundation
/// format policy and mobile classification) on top of the same capability surface.
library;

import 'dart:io' show Platform;

import 'package:flutter/foundation.dart'
    show TargetPlatform, debugDefaultTargetPlatformOverride;
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The host platform, in the app's own vocabulary (not `dart:io`'s).
enum HostOs {
  linux,
  android,
  ios,
  windows,
  unknown;

  /// The current process's platform.
  ///
  /// Uses `dart:io`'s host flags like the original capability detection; only an
  /// explicit test override (`debugDefaultTargetPlatformOverride`, WP9.7) lets a
  /// Linux test VM exercise the iOS answers. Flutter's plain `defaultTargetPlatform`
  /// defaults to Android under `flutter test` and must not be used directly here.
  static HostOs detect() {
    final TargetPlatform? override = debugDefaultTargetPlatformOverride;
    if (override != null) {
      return switch (override) {
        TargetPlatform.linux => HostOs.linux,
        TargetPlatform.android => HostOs.android,
        TargetPlatform.iOS => HostOs.ios,
        TargetPlatform.windows => HostOs.windows,
        _ => HostOs.unknown,
      };
    }
    if (Platform.isLinux) {
      return HostOs.linux;
    }
    if (Platform.isAndroid) {
      return HostOs.android;
    }
    if (Platform.isIOS) {
      return HostOs.ios;
    }
    if (Platform.isWindows) {
      return HostOs.windows;
    }
    return HostOs.unknown;
  }
}

/// Formats the iOS backend (`packages/azurose_platform/ios`, WP9.4) can decode through
/// `AVAudioEngine`: FLAC, ALAC, AAC/M4A, MP3, WAV and AIFF. Ogg Vorbis, Opus, DSD, APE,
/// WavPack and Musepack are not supported and the library greys those rows out (WP9.7).
const Set<String> _iosSupportedFormats = <String>{
  'flac',
  'alac',
  'aac',
  'm4a',
  'mp3',
  'wav',
  'aiff',
  'aif',
};

const Set<String> _iosUnsupportedFormats = <String>{
  'ogg',
  'oga',
  'opus',
  'dsf',
  'dff',
  'dsd',
  'ape',
  'wv',
  'mpc',
};

/// What the current host can do.
final class PlatformCapabilities {
  const PlatformCapabilities(this.os);

  final HostOs os;

  /// Linux, Windows: keyboard, hover, right-click, a title bar.
  bool get isDesktop => os == HostOs.linux || os == HostOs.windows;

  /// Android: system back, runtime media permissions and edge-to-edge.
  bool get isAndroid => os == HostOs.android;

  /// iOS: sandboxed Documents/Files app library, Cupertino back-swipe and the
  /// AVFoundation format policy (WP9.3/WP9.4/WP9.7).
  bool get isIos => os == HostOs.ios;

  /// The mobile form factors share the touch-first compact layouts.
  bool get isMobile => isAndroid || isIos;

  /// Only the desktop app integrates with a StatusNotifierItem tray.
  bool get hasTray => os == HostOs.linux || os == HostOs.windows;

  /// Bit-perfect output exists on Linux (ALSA), Android (USB/DSD) and Windows (WASAPI).
  bool get supportsDirectOutput =>
      os == HostOs.linux || os == HostOs.android || os == HostOs.windows;

  /// The separate mini-player window is a desktop feature (UX_SPEC §2.4).
  bool get supportsMiniPlayerWindow => isDesktop;

  /// Whether [pathOrCodec] is an audio format this host can play.
  ///
  /// Every host except iOS accepts every format (no behavior change on Linux,
  /// Android or Windows). On iOS the AVFoundation backend supports FLAC, ALAC,
  /// AAC/M4A, MP3, WAV and AIFF; Ogg Vorbis/Opus, DSD (`.dsf`/`.dff`), APE,
  /// WavPack and Musepack are not supported (WP9.4 format policy).
  ///
  /// [pathOrCodec] may be a platform track key / file path or a codec label
  /// (`FLAC`, `DSD64`, `Ogg Vorbis`, …). When a path has no recognizable
  /// extension, pass the track's [codec] label as the fallback; unknown or
  /// empty values stay playable so a new container is never hidden by mistake.
  bool supportsAudioFormat(String? pathOrCodec, {String? codec}) {
    if (!isIos) {
      return true;
    }
    final String? primary = _iosFormatToken(pathOrCodec);
    if (_isKnownIosFormat(primary)) {
      return _iosSupportedFormats.contains(primary);
    }
    final String? fallback = _iosFormatToken(codec);
    if (_isKnownIosFormat(fallback)) {
      return _iosSupportedFormats.contains(fallback);
    }
    return true;
  }
}

bool _isKnownIosFormat(String? token) =>
    token != null &&
    (_iosSupportedFormats.contains(token) ||
        _iosUnsupportedFormats.contains(token));

/// Extracts the extension or normalizes the codec label to one of the policy tokens.
///
/// Paths use the last segment (so a dot in a directory name is ignored) and then
/// the extension; track keys like `root:<rootId>/song.ogg` resolve to `ogg`.
String? _iosFormatToken(String? raw) {
  if (raw == null) {
    return null;
  }
  String value = raw.trim().toLowerCase();
  if (value.isEmpty) {
    return null;
  }
  final int slash = value.lastIndexOf('/');
  final int backslash = value.lastIndexOf(r'\');
  final int separator = slash > backslash ? slash : backslash;
  if (separator >= 0) {
    value = value.substring(separator + 1);
  }
  final int dot = value.lastIndexOf('.');
  if (dot >= 0) {
    value = value.substring(dot + 1);
  }
  value = value.trim();
  if (value.isEmpty) {
    return null;
  }
  // Codec labels the engine reports can carry a profile suffix (`DSD64`,
  // `DSD128`, `MP3 320`) or a display name (`Ogg Vorbis`, `WavPack`).
  if (value.startsWith('dsd')) {
    return 'dsd';
  }
  if (value.contains('vorbis') || value.contains('ogg')) {
    return 'ogg';
  }
  if (value.contains('opus')) {
    return 'opus';
  }
  if (value.contains('wavpack') || value == 'wv') {
    return 'wv';
  }
  if (value.contains('monkey') || value.startsWith('ape')) {
    return 'ape';
  }
  if (value.contains('musepack') || value.startsWith('mpc')) {
    return 'mpc';
  }
  if (value.contains('alac') || value.contains('apple lossless')) {
    return 'alac';
  }
  if (value.contains('flac')) {
    return 'flac';
  }
  if (value.contains('aiff')) {
    return 'aiff';
  }
  if (value.contains('aac')) {
    return 'aac';
  }
  if (value.startsWith('mpeg') || value.startsWith('mp3')) {
    return 'mp3';
  }
  return value;
}

/// The host capabilities.
final Provider<PlatformCapabilities> capabilitiesProvider =
    Provider<PlatformCapabilities>(
      (Ref ref) => PlatformCapabilities(HostOs.detect()),
      name: 'capabilities',
    );
