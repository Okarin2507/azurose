/// The equalizer editor state: draft, saved profiles, presets and the Rust curve
/// (UX_SPEC §4.8). Edits apply live (`Audio::ApplyPeqProfile`, no EQ enable, no settings
/// event) debounced, then re-sample the curve from Rust (§3.1: points, never pictures).
/// Save/delete/import reload the engine's authoritative lists; an external change to the
/// live profile (a backup import) is followed on the next settings generation.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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

final class PeqController extends AsyncNotifier<PeqEditorState> {
  Bridge get _bridge => ref.read(bridgeProvider);

  Timer? _debounce;
  int _applyToken = 0;
  int _reloadToken = 0;
  int _profilesToken = 0;

  /// Whether a draft edit is waiting for its debounced apply (or applying now). While
  /// true, a reload must not replace the draft: the edit has not reached the engine yet,
  /// so the engine's live profile is still the pre-edit one.
  bool _applyPending = false;

  /// The live profile as last READ from the engine (never the last one sent): on direct
  /// output the engine emits Saved without storing an applied profile, so only a value
  /// the engine itself reports can tell an external change from our own apply.
  PeqProfile? _lastLive;

  @override
  Future<PeqEditorState> build() async {
    ref.onDispose(() => _debounce?.cancel());
    // A settings save landing elsewhere (import/save/delete, the EQ switch, a backup
    // import) bumps the generation: refresh the profile list and follow the live profile
    // only if the engine reports a different one than it did last time.
    ref.listen<int>(
      projectionProvider.select(
        (ProjectionState state) => state.snapshot?.settingsGeneration ?? 0,
      ),
      (int? previous, int next) {
        if (previous != null && next != previous) {
          unawaited(_syncFromEngine(force: false));
        }
      },
    );
    final PeqProfile current = await _bridge.currentPeqProfile();
    _lastLive = current;
    final List<PeqProfile> profiles = await _bridge.peqProfiles();
    final List<PeqProfile> presets = await _bridge.builtinPeqPresets();
    final PeqCurve response = await _bridge.peqResponseCurve(current);
    return PeqEditorState(
      draft: current.copyWith(effectivePreamp: response.effectivePreamp),
      profiles: profiles,
      presets: presets,
      curve: response.points,
    );
  }

  PeqEditorState? get _state => state.value;

  void _set(PeqEditorState next) => state = AsyncData<PeqEditorState>(next);

  /// Cancels any pending debounced apply and invalidates an in-flight [applyNow], so a
  /// profile operation's state cannot be overwritten by a stale apply completing late.
  void _invalidatePendingApply() {
    _debounce?.cancel();
    _applyToken++;
    _applyPending = false;
  }

  /// Loads [profile] into the editor and applies it live (without enabling EQ).
  Future<bool> selectProfile(PeqProfile profile) async {
    final PeqEditorState? current = _state;
    if (current == null) {
      return false;
    }
    _invalidatePendingApply();
    _set(current.copyWith(draft: profile));
    return applyNow();
  }

  /// Replaces the draft and schedules the debounced live apply.
  void editDraft(PeqProfile draft) {
    final PeqEditorState? current = _state;
    if (current == null) {
      return;
    }
    _applyPending = true;
    _set(current.copyWith(draft: draft));
    _scheduleApply();
  }

  /// Edits one band of the draft.
  void updateBand(int index, PeqBand band) =>
      _editWith((PeqProfile draft) => draft.withBand(index, band));

  void addBand() => _editWith((PeqProfile draft) => draft.withAddedBand());

  void removeBand(int index) =>
      _editWith((PeqProfile draft) => draft.withoutBand(index));

  void setPreamp(double db) => _editWith(
    (PeqProfile draft) => draft.autoPreamp ? null : draft.copyWith(preamp: db),
  );

  void setAutoPreamp(bool enabled) =>
      _editWith((PeqProfile draft) => draft.withAutoPreamp(enabled));

  /// Applies a pure draft edit; `null` from [edit] means "not applicable".
  void _editWith(PeqProfile? Function(PeqProfile draft) edit) {
    final PeqProfile? current = _state?.draft;
    final PeqProfile? next = current == null ? null : edit(current);
    if (next != null) {
      editDraft(next);
    }
  }

  void _scheduleApply() {
    _debounce?.cancel();
    final int token = ++_applyToken;
    _debounce = Timer(peqApplyDebounce, () {
      if (token == _applyToken) {
        unawaited(applyNow());
      }
    });
  }

  /// Applies the draft live and re-samples the curve now (the debounce target).
  ///
  /// The response also carries the preamp Rust actually applied (the computed auto preamp
  /// when on), which replaces the draft's stale copy — otherwise toggling Auto preamp or
  /// boosting a band while it is on would show the old effective value. State is re-read
  /// after the awaits and the token re-checked, so a stale apply cannot overwrite a newer
  /// edit or a profile operation that landed meanwhile.
  Future<bool> applyNow() async {
    final PeqEditorState? current = _state;
    if (current == null) {
      return false;
    }
    final int token = _applyToken;
    final PeqProfile draft = current.draft;
    try {
      await _bridge.applyPeqProfile(draft);
      final PeqCurve response = await _bridge.peqResponseCurve(draft);
      if (token != _applyToken) {
        return true;
      }
      final PeqEditorState? latest = _state;
      if (latest == null) {
        return true;
      }
      _applyPending = false;
      _set(
        latest.copyWith(
          draft: latest.draft.copyWith(
            effectivePreamp: response.effectivePreamp,
          ),
          curve: response.points,
        ),
      );
      return true;
    } on Object catch (error) {
      debugPrint('PeqController.applyNow failed: $error');
      if (token == _applyToken) {
        _applyPending = false;
      }
      return false;
    }
  }

  /// Saves the draft under [name] (making it live), then reloads the profile lists.
  Future<bool> saveAs(String name) async {
    final PeqEditorState? current = _state;
    if (current == null) {
      return false;
    }
    final PeqProfile named = current.draft.copyWith(name: name.trim());
    if (named.name.isEmpty) {
      return false;
    }
    _invalidatePendingApply();
    try {
      await _bridge.savePeqProfile(named);
      _set(current.copyWith(draft: named));
      await _syncFromEngine(force: true);
      return true;
    } on Object catch (error) {
      debugPrint('PeqController.saveAs failed: $error');
      return false;
    }
  }

  /// Deletes the draft's named profile, then reloads (a deleted live profile becomes CUSTOM).
  Future<bool> deleteCurrent() async {
    final PeqEditorState? current = _state;
    if (current == null) {
      return false;
    }
    _invalidatePendingApply();
    try {
      await _bridge.deletePeqProfile(current.draft.name);
      await _syncFromEngine(force: true);
      return true;
    } on Object catch (error) {
      debugPrint('PeqController.deleteCurrent failed: $error');
      return false;
    }
  }

  /// Imports an APO/AutoEQ file, then reloads so the editor shows it.
  Future<bool> importFile(String path) async {
    _invalidatePendingApply();
    try {
      await _bridge.importPeqFile(path);
      await _syncFromEngine(force: true);
      return true;
    } on Object catch (error) {
      debugPrint('PeqController.importFile failed: $error');
      return false;
    }
  }

  /// Exports the draft to [dest] as an Equalizer APO text file.
  Future<bool> exportFile(String dest) async {
    final PeqEditorState? current = _state;
    if (current == null) {
      return false;
    }
    try {
      await _bridge.exportPeqFile(current.draft, dest);
      return true;
    } on Object catch (error) {
      debugPrint('PeqController.exportFile failed: $error');
      return false;
    }
  }

  /// Resets the draft to the flat profile and applies it.
  Future<bool> resetDraft() async {
    try {
      final PeqProfile flat = await _bridge.flatPeqProfile();
      final bool selected = await selectProfile(flat);
      return selected;
    } on Object catch (error) {
      debugPrint('PeqController.resetDraft failed: $error');
      return false;
    }
  }

  /// Reloads the profile list and the live profile from the engine.
  ///
  /// [force] (after an explicit save/delete/import) always loads the live profile into
  /// the editor; otherwise (the settings-generation path) it is loaded only when the
  /// engine reports a different one than on the last read — an external change such as
  /// a backup import, never our own apply, which on direct output is not stored. Either
  /// way a pending or newer edit keeps the draft (the engine does not have it yet), and
  /// a pending debounced apply is never cancelled here. Each path has its own token.
  Future<void> _syncFromEngine({required bool force}) async {
    final int token = force ? ++_reloadToken : ++_profilesToken;
    final int applyToken = _applyToken;
    try {
      final PeqProfile live = await _bridge.currentPeqProfile();
      final List<PeqProfile> profiles = await _bridge.peqProfiles();
      final PeqCurve? response = force || live != _lastLive
          ? await _bridge.peqResponseCurve(live)
          : null;
      if (token != (force ? _reloadToken : _profilesToken)) {
        return;
      }
      _lastLive = live;
      final PeqEditorState? latest = _state;
      if (latest == null) {
        return;
      }
      if (response == null || _applyPending || applyToken != _applyToken) {
        _set(latest.copyWith(profiles: profiles));
        return;
      }
      _set(
        latest.copyWith(
          draft: live.copyWith(effectivePreamp: response.effectivePreamp),
          profiles: profiles,
          curve: response.points,
        ),
      );
    } on Object catch (error) {
      debugPrint('PeqController._syncFromEngine failed: $error');
    }
  }
}

/// The equalizer editor state.
final AsyncNotifierProvider<PeqController, PeqEditorState>
peqControllerProvider = AsyncNotifierProvider<PeqController, PeqEditorState>(
  PeqController.new,
  name: 'peqEditor',
);
