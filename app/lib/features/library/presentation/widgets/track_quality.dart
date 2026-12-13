/// The quality label of one track row (UX_SPEC §4.2): `FLAC 24/96`,
/// `FLAC 16/44.1`; a lossy file shows its codec only; a zero bit depth or
/// rate is omitted.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// Formats [track]'s codec, bit depth and sample rate for the Quality column.
String trackQualityLabel(TrackRow track) {
  final String codec = track.codec.trim();
  if (codec.isEmpty) {
    return '';
  }
  final String? rate = track.sampleRate > 0
      ? _khzLabel(track.sampleRate)
      : null;
  if (track.bitsPerSample > 0 && rate != null) {
    return '$codec ${track.bitsPerSample}/$rate';
  }
  if (track.bitsPerSample > 0) {
    return '$codec ${track.bitsPerSample}';
  }
  return rate == null ? codec : '$codec $rate';
}

String _khzLabel(int sampleRate) {
  final double khz = sampleRate / 1000;
  return khz == khz.roundToDouble() ? '${khz.toInt()}' : '$khz';
}
