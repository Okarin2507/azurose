/// The full player's spec chip (WP5.3, UX_SPEC §4.7).
///
/// A plain, unclickable label (an official `Chip`) formatted by the UI from
/// `StreamInfo` (§10.1: the codec, rate and bitrate of a *streamed* track).
/// Local files carry no codec/bitrate in the playback snapshot (`TrackRef`
/// is key/title/artist/album/duration), so for them the chip renders
/// nothing and the output chip beside it carries the path numbers when the
/// backend reported them — capability-driven visibility (§2.7), never a
/// fabricated label.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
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

/// The plain spec chip; renders nothing without a label.
class StreamSpecChip extends StatelessWidget {
  const StreamSpecChip({required this.label, super.key});

  final String? label;

  @override
  Widget build(BuildContext context) {
    final String? text = label;
    if (text == null) {
      return const SizedBox.shrink();
    }
    return Chip(label: Text(text));
  }
}
