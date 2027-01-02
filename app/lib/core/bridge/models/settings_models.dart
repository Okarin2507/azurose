/// The settings models the bridge interface carries: every persisted field of the Rust
/// `SettingsDto`, plus the PEQ profile shapes the equalizer editor draws and edits.
///
/// [AppSettings] lives in `app_settings.dart` (file-size rule, §3.8 Dart rule 3); this file
/// holds the enums and the parametric-EQ types. No generated `src/rust` type appears here
/// (§3.8 Dart rule 1); `frb_settings_bridge.dart` maps the DTOs.
library;

export 'package:azurose/core/bridge/models/app_settings.dart';

/// ReplayGain mode, as the engine stores it (`no` / `track` / `album`).
enum ReplayGainMode {
  off,
  track,
  album;

  /// The setting string for this mode (the engine's `ReplayGainMode::as_setting`).
  String get settingValue => switch (this) {
    ReplayGainMode.off => 'no',
    ReplayGainMode.track => 'track',
    ReplayGainMode.album => 'album',
  };

  /// Maps a stored setting string; anything unknown is off (as mpv does).
  static ReplayGainMode fromSetting(String mode) => switch (mode) {
    'track' => ReplayGainMode.track,
    'album' => ReplayGainMode.album,
    _ => ReplayGainMode.off,
  };
}

/// How volume keys follow a direct ALSA device (the Rust `DirectVolumeBridge`).
enum DirectVolumeBridge { virtualSink, hardwareOnly }

/// Which GPU the window prefers (the Rust `GpuPreference`); applies after restart.
enum GpuPreference { igpu, dgpu }

/// The windowing backend (the Rust `DisplayBackend`); applies after restart.
enum DisplayBackendPref { auto, wayland, x11 }

/// YouTube Music stream quality (hidden until P10; carried for save round-trips).
enum YtmQuality { low, normal, high }

/// Tallest YouTube Music video stream (hidden until P10; carried for round-trips).
enum YtmVideoMaxHeight { p480, p720, p1080 }

/// One parametric-EQ filter type (the core `PeqFilterType`).
enum PeqFilterType {
  pk,
  lsq,
  hsq,
  lp,
  hp;

  /// Whether this filter type takes a gain in decibels (low/high pass do not).
  bool get usesGain => this != PeqFilterType.lp && this != PeqFilterType.hp;
}

/// One band of a PEQ profile, as the editor shows it.
///
/// Ranges match the Rust core: frequency `20..=20000` Hz, gain `-24..=24` dB (unused by
/// low/high pass), Q `0.1..=20`.
final class PeqBand {
  const PeqBand({
    required this.enabled,
    required this.filterType,
    required this.freq,
    required this.gain,
    required this.q,
  });

  final bool enabled;
  final PeqFilterType filterType;

  /// Center frequency in Hz.
  final double freq;

  /// Gain in decibels.
  final double gain;

  /// The Q factor.
  final double q;

  PeqBand copyWith({
    bool? enabled,
    PeqFilterType? filterType,
    double? freq,
    double? gain,
    double? q,
  }) => PeqBand(
    enabled: enabled ?? this.enabled,
    filterType: filterType ?? this.filterType,
    freq: freq ?? this.freq,
    gain: gain ?? this.gain,
    q: q ?? this.q,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is PeqBand &&
          enabled == other.enabled &&
          filterType == other.filterType &&
          freq == other.freq &&
          gain == other.gain &&
          q == other.q;

  @override
  int get hashCode => Object.hash(enabled, filterType, freq, gain, q);
}

/// A parametric-EQ profile: preamp plus bands (at most 32, enforced by the engine).
final class PeqProfile {
  const PeqProfile({
    required this.name,
    required this.preamp,
    required this.autoPreamp,
    required this.effectivePreamp,
    required this.bands,
  });

  final String name;

  /// The stored preamp in decibels.
  final double preamp;

  /// Whether the applied preamp is recomputed from the bands.
  final bool autoPreamp;

  /// The preamp actually applied: [preamp], or the computed one when [autoPreamp].
  final double effectivePreamp;

  final List<PeqBand> bands;

  PeqProfile copyWith({
    String? name,
    double? preamp,
    bool? autoPreamp,
    double? effectivePreamp,
    List<PeqBand>? bands,
  }) => PeqProfile(
    name: name ?? this.name,
    preamp: preamp ?? this.preamp,
    autoPreamp: autoPreamp ?? this.autoPreamp,
    effectivePreamp: effectivePreamp ?? this.effectivePreamp,
    bands: bands ?? this.bands,
  );

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is PeqProfile &&
          name == other.name &&
          preamp == other.preamp &&
          autoPreamp == other.autoPreamp &&
          effectivePreamp == other.effectivePreamp &&
          _bandsEqual(bands, other.bands);

  @override
  int get hashCode => Object.hash(
    name,
    preamp,
    autoPreamp,
    effectivePreamp,
    Object.hashAll(bands),
  );
}

bool _bandsEqual(List<PeqBand> a, List<PeqBand> b) {
  if (identical(a, b)) {
    return true;
  }
  if (a.length != b.length) {
    return false;
  }
  for (int i = 0; i < a.length; i++) {
    if (a[i] != b[i]) {
      return false;
    }
  }
  return true;
}

/// The response of a profile: sampled curve points plus the preamp actually applied.
///
/// The points exclude the preamp (the graph draws the bands alone, as the legacy app did);
/// [effectivePreamp] is the stored preamp, or the computed auto preamp when auto is on, so
/// the editor can show and adopt the real value after an edit.
final class PeqCurve {
  const PeqCurve({required this.points, required this.effectivePreamp});

  final List<PeqCurvePoint> points;
  final double effectivePreamp;
}

/// One point of the response graph: gain in decibels at a frequency in Hz.
///
/// Points are log-spaced in frequency and summed in Rust (overlapping bands interact), so
/// Dart only maps points to pixels (§3.1: PEQ curves are precomputed point arrays).
final class PeqCurvePoint {
  const PeqCurvePoint({required this.freqHz, required this.db});

  final double freqHz;
  final double db;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is PeqCurvePoint && freqHz == other.freqHz && db == other.db;

  @override
  int get hashCode => Object.hash(freqHz, db);
}
