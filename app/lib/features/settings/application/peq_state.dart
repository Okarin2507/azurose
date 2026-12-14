/// The equalizer editor's pure state and helpers (UX_SPEC §4.8, D-28): the draft state,
/// the pure draft edits and the direct-output test. No providers and no bridge calls
/// live here (§3.8 Dart rule 4); `peq_controller.dart` owns the live apply.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// How long an edit waits before it is applied live and the curve is re-sampled.
const Duration peqApplyDebounce = Duration(milliseconds: 200);

/// The most bands a profile may hold (the engine enforces the same limit).
const int peqMaxBands = 32;

/// The band "Add band" appends: a neutral 1 kHz peak.
const PeqBand peqDefaultBand = PeqBand(
  enabled: true,
  filterType: PeqFilterType.pk,
  freq: 1000,
  gain: 0,
  q: 1.41,
);

/// Whether bit-perfect (direct) output is active in [snapshot] (D-28).
///
/// The live Direct status is authoritative; the audio state's direct flag is the
/// fallback before any Direct status has arrived (the same test the playback
/// group's crossfade row uses).
bool directOutputActive(AppSnapshot? snapshot) =>
    snapshot?.platform.directStatus?.directActive ??
    snapshot?.audio.isDirect ??
    false;

/// The editor's full state.
final class PeqEditorState {
  const PeqEditorState({
    required this.draft,
    required this.profiles,
    required this.presets,
    required this.curve,
  });

  final PeqProfile draft;
  final List<PeqProfile> profiles;
  final List<PeqProfile> presets;

  /// The draft's response curve from Rust (160 log-spaced points, 20 Hz..20 kHz).
  final List<PeqCurvePoint> curve;

  PeqEditorState copyWith({
    PeqProfile? draft,
    List<PeqProfile>? profiles,
    List<PeqProfile>? presets,
    List<PeqCurvePoint>? curve,
  }) => PeqEditorState(
    draft: draft ?? this.draft,
    profiles: profiles ?? this.profiles,
    presets: presets ?? this.presets,
    curve: curve ?? this.curve,
  );

  /// Every profile the picker offers: saved first, then built-in presets by name.
  List<PeqProfile> get selectable => <PeqProfile>[
    ...profiles,
    for (final PeqProfile preset in presets)
      if (!profiles.any((PeqProfile saved) => saved.name == preset.name))
        preset,
  ];
}

/// Pure draft edits; each returns `null` when the edit does not apply.
extension PeqDraftEdits on PeqProfile {
  /// This profile with band [index] replaced by [band].
  PeqProfile? withBand(int index, PeqBand band) {
    if (index < 0 || index >= bands.length) {
      return null;
    }
    return copyWith(bands: List<PeqBand>.from(bands)..[index] = band);
  }

  /// This profile with [peqDefaultBand] appended, unless it is full.
  PeqProfile? withAddedBand() {
    if (bands.length >= peqMaxBands) {
      return null;
    }
    return copyWith(bands: <PeqBand>[...bands, peqDefaultBand]);
  }

  /// This profile without band [index].
  PeqProfile? withoutBand(int index) {
    if (index < 0 || index >= bands.length) {
      return null;
    }
    return copyWith(bands: List<PeqBand>.from(bands)..removeAt(index));
  }

  /// This profile with auto preamp switched; turning it off adopts the effective value
  /// as the stored preamp, so the applied level does not jump.
  PeqProfile withAutoPreamp(bool enabled) =>
      copyWith(autoPreamp: enabled, preamp: enabled ? preamp : effectivePreamp);
}
