/// The equalizer editor controller: draft, saved profiles, presets and the Rust curve
/// (UX_SPEC §4.8). Edits apply live (`Audio::ApplyPeqProfile`, no EQ enable, no settings
/// event) debounced, then re-sample the curve from Rust (§3.1: points, never pictures).
/// Save/delete/import reload the engine's authoritative lists; an external change to the
/// live profile (a backup import) is followed on the next settings generation. While
/// bit-perfect (direct) output is active (D-28) edits/applies/writes are refused here
/// as well as disabled in the UI (export stays available); pure state is in
/// `peq_state.dart`.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/application/peq_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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

  /// Whether bit-perfect (direct) output is active (D-28), mirrored from the snapshot:
  /// while true every edit/apply/profile write below is refused, so the stored profile
  /// is kept untouched until standard output returns.
  bool _directActive = false;

  @override
  Future<PeqEditorState> build() async {
    ref.onDispose(() => _debounce?.cancel());
    // Direct output gates every write (D-28): seed from the snapshot, then follow it;
    // becoming direct cancels/invalidates any pending or in-flight apply.
    _directActive = directOutputActive(ref.read(snapshotProvider));
    ref.listen<bool>(
      snapshotProvider.select((AppSnapshot? s) => directOutputActive(s)),
      (bool? previous, bool next) {
        _directActive = next;
        if (next) {
          _invalidatePendingApply();
          if (_state != null) {
            unawaited(_syncFromEngine(force: true));
          }
        }
      },
    );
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
    if (_directActive || current == null) {
      return false;
    }
    _invalidatePendingApply();
    _set(current.copyWith(draft: profile));
    return applyNow();
  }

  /// Replaces the draft and schedules the debounced live apply.
  void editDraft(PeqProfile draft) {
    final PeqEditorState? current = _state;
    if (_directActive || current == null) {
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
    if (_directActive || current == null) {
      _applyPending = false;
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
    if (_directActive || current == null) {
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
    if (_directActive || current == null) {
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
    if (_directActive) {
      return false;
    }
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
  /// Read-only, so it stays available while direct output is active (D-28).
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

  /// Resets the draft to the flat profile and applies it (via [selectProfile],
  /// so it is refused while direct output is active like every profile write).
  Future<bool> resetDraft() async {
    if (_directActive) {
      return false;
    }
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
