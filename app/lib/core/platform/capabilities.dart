/// Capability queries: which controls and groups a platform gets (§3.8 `core/platform`,
/// UX_SPEC §2.7).
///
/// Destinations never change with capabilities; individual controls do, and a hidden control also
/// disappears from settings search. P4 only needs the host OS and the desktop-only answers; the
/// feature gates (`BackendCaps`) arrive with P5/P6.
library;

import 'dart:io' show Platform;

import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The host platform, in the app's own vocabulary (not `dart:io`'s).
enum HostOs {
  linux,
  android,
  ios,
  windows,
  unknown;

  /// The current process's platform.
  static HostOs detect() {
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

/// What the current host can do.
final class PlatformCapabilities {
  const PlatformCapabilities(this.os);

  final HostOs os;

  /// Linux, Windows: keyboard, hover, right-click, a title bar.
  bool get isDesktop => os == HostOs.linux || os == HostOs.windows;

  /// Android: system back, runtime media permissions and edge-to-edge.
  bool get isAndroid => os == HostOs.android;

  /// Only the desktop app integrates with a StatusNotifierItem tray.
  bool get hasTray => os == HostOs.linux || os == HostOs.windows;

  /// Bit-perfect output exists on Linux (ALSA), Android (USB/DSD) and Windows (WASAPI).
  bool get supportsDirectOutput =>
      os == HostOs.linux || os == HostOs.android || os == HostOs.windows;

  /// The separate mini-player window is a desktop feature (UX_SPEC §2.4).
  bool get supportsMiniPlayerWindow => isDesktop;
}

/// The host capabilities.
final Provider<PlatformCapabilities> capabilitiesProvider =
    Provider<PlatformCapabilities>(
      (Ref ref) => PlatformCapabilities(HostOs.detect()),
      name: 'capabilities',
    );
