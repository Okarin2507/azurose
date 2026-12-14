/// Small formatting helpers shared by the player and the lists.
library;

import 'dart:math' as math;

/// `m:ss` for under an hour, `h:mm:ss` above it; `--:--` when the duration is unknown.
String formatDuration(double seconds) {
  if (!seconds.isFinite || seconds < 0) {
    return '--:--';
  }
  final int total = seconds.round();
  final int hours = total ~/ 3600;
  final int minutes = (total % 3600) ~/ 60;
  final int secs = total % 60;
  final String mm = minutes.toString().padLeft(hours > 0 ? 2 : 1, '0');
  final String ss = secs.toString().padLeft(2, '0');
  if (hours > 0) {
    return '$hours:$mm:$ss';
  }
  return '$mm:$ss';
}

/// Clamps [value] into `[min, max]`, tolerating NaN.
double clampDouble(double value, double min, double max) {
  if (value.isNaN) {
    return min;
  }
  return math.min(math.max(value, min), max);
}

/// The quality label of one track row (UX_SPEC §4.2): `FLAC 24/96`,
/// `FLAC 16/44.1`; a lossy file shows its codec only; a zero bit depth is
/// omitted. Mirrors the library Tracks tab's label from primitive fields.
String formatTrackQuality({
  required String codec,
  required int bitsPerSample,
  required int sampleRate,
}) {
  final String label = codec.trim();
  if (label.isEmpty) {
    return '';
  }
  // Lossy files report a sample rate but no bit depth; the rate alone must
  // not leak into the label ("MP3", never "MP3 44.1").
  if (bitsPerSample <= 0) {
    return label;
  }
  if (sampleRate <= 0) {
    return '$label $bitsPerSample';
  }
  final double khz = sampleRate / 1000;
  final String rate = khz == khz.roundToDouble() ? '${khz.toInt()}' : '$khz';
  return '$label $bitsPerSample/$rate';
}
