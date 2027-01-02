/// The full player's spec chip (WP5.3, UX_SPEC §4.7; local files D-28).
///
/// A plain, unclickable label (an official `Chip`): for streamed tracks
/// formatted from `StreamInfo` (§10.1), for local files from the
/// `TrackRef` spec fields (codec · rate · bits · bitrate, each segment
/// only when the engine reported it). Nothing fabricated: no codec, no
/// chip (§2.7).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/presentation/widgets/bar/output_chip.dart';
import 'package:material_ui/material_ui.dart';

/// The spec label for a streamed [streamInfo] belonging to [trackKey], or
/// null when the chip must not render (another track's stream, or a field
/// the provider did not report).
String? streamSpecLabel(
  AppLocalizations l10n,
  StreamInfo? streamInfo,
  String? trackKey,
) {
  if (streamInfo == null || trackKey == null) {
    return null;
  }
  if (streamInfo.key != trackKey || streamInfo.codec.trim().isEmpty) {
    return null;
  }
  if (streamInfo.sampleRate <= 0 || streamInfo.bitrateKbps <= 0) {
    return null;
  }
  return l10n.playerSpecStream(
    streamInfo.codec.trim().toUpperCase(),
    formatKhz(streamInfo.sampleRate),
    streamInfo.bitrateKbps,
  );
}

/// The full spec label for [track]: streamed first (`StreamInfo` for
/// this track's key), then the local `TrackRef` fields, each ARB
/// template covering one presence combination (D-28). Null renders no
/// chip.
String? specChipLabel(
  AppLocalizations l10n,
  Track? track,
  StreamInfo? streamInfo,
) {
  final String? streamed = streamSpecLabel(l10n, streamInfo, track?.key);
  if (streamed != null) {
    return streamed;
  }
  if (track == null || track.codec.trim().isEmpty) {
    return null;
  }
  final String codec = track.codec.trim().toUpperCase();
  final String? rate = track.sampleRate > 0
      ? formatKhz(track.sampleRate)
      : null;
  if (rate != null && track.bitsPerSample > 0 && track.bitrateKbps > 0) {
    return l10n.playerSpecLocalFull(
      codec,
      rate,
      track.bitsPerSample,
      track.bitrateKbps,
    );
  }
  if (rate != null && track.bitsPerSample > 0) {
    return l10n.playerSpecLocalNoBitrate(codec, rate, track.bitsPerSample);
  }
  if (rate != null && track.bitrateKbps > 0) {
    return l10n.playerSpecLocalLossy(codec, rate, track.bitrateKbps);
  }
  if (rate != null) {
    return l10n.playerSpecLocalRateOnly(codec, rate);
  }
  return codec;
}

/// The plain spec chip; renders nothing without a label.
class StreamSpecChip extends StatelessWidget {
  const StreamSpecChip({
    required this.label,
    this.onDarkBackdrop = false,
    super.key,
  });

  final String? label;

  /// Over the blurred-cover dark scrim (the wide full player in a light
  /// scheme) the default chip label is dark text straight on the scrim;
  /// this flag gives the chip an explicit surface fill with its paired
  /// `onSurface` label so it stays readable there.
  final bool onDarkBackdrop;

  @override
  Widget build(BuildContext context) {
    final String? text = label;
    if (text == null) {
      return const SizedBox.shrink();
    }
    if (!onDarkBackdrop) {
      final ColorScheme scheme = Theme.of(context).colorScheme;
      return Chip(
        backgroundColor: scheme.surfaceContainerHigh,
        side: BorderSide.none,
        label: Text(text),
      );
    }
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Chip(
      backgroundColor: scheme.surfaceContainerHigh,
      side: BorderSide(color: scheme.outline),
      labelStyle: TextStyle(color: scheme.onSurface),
      label: Text(text),
    );
  }
}
