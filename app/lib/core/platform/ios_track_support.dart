/// iOS unsupported-format row treatment (WP9.7, WP9.4 format policy).
///
/// The iOS AVFoundation backend cannot decode Ogg Vorbis/Opus, DSD, APE,
/// WavPack or Musepack; those rows are dimmed, labelled and non-interactive so
/// tapping one never reaches a cryptic playback failure. Everywhere else the
/// helpers are no-ops so goldens and behavior stay unchanged.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show Tooltip;

/// Whether a track identified by [key] and optional [codec] is a format the
/// iOS backend cannot play.
///
/// Returns false on every other host (Linux, Android, Windows). On iOS the
/// path is checked first and the codec label is the fallback for extensionless
/// `root:` keys.
bool isIosUnsupportedFormat(
  PlatformCapabilities caps, {
  required String key,
  String? codec,
}) => caps.isIos && !caps.supportsAudioFormat(key, codec: codec);

/// Whether [track] is a format the iOS backend cannot play.
bool isIosUnsupportedTrack(PlatformCapabilities caps, TrackRow track) =>
    isIosUnsupportedFormat(caps, key: track.key, codec: track.codec);

/// Appends the localized unsupported label to a row's subtitle on iOS.
String? iosTrackSubtitle(
  String? subtitle, {
  required bool unsupported,
  required String label,
}) {
  if (!unsupported) {
    return subtitle;
  }
  if (subtitle == null || subtitle.isEmpty) {
    return label;
  }
  return '$subtitle · $label';
}

/// Dims [child] and wraps it in the localized tooltip when [unsupported].
class IosTrackSupport extends StatelessWidget {
  const IosTrackSupport({
    required this.unsupported,
    required this.label,
    required this.child,
    super.key,
  });

  final bool unsupported;
  final String label;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (!unsupported) {
      return child;
    }
    return Tooltip(
      message: label,
      child: Opacity(opacity: 0.55, child: child),
    );
  }
}
