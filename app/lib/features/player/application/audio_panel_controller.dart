/// The O4 audio panel's engine calls and its live settings (WP5.6).
///
/// The panel sends the dedicated audio commands, never a whole-settings save, and reports a
/// failed command as false so the surface can show one error line. The settings read follows the
/// projection store's settings generation, so a save elsewhere refreshes the panel.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The live settings the panel edits.
final audioPanelSettingsProvider = FutureProvider<AppSettings>(
  (Ref ref) {
    ref.watch(projectionStateSettingsGenerationProvider);
    return ref.read(bridgeProvider).settings();
  },
  retry: (int retryCount, Object error) => null,
  name: 'audioPanelSettings',
);

/// The engine's live PEQ profile, for the panel's equalizer switch subtitle.
/// `autoDispose` ensures reopening the panel after an `applyPeqProfile` call
/// (which does not bump `settingsGeneration`) fetches the active profile fresh.
final audioPanelPeqProfileProvider = FutureProvider.autoDispose<PeqProfile>(
  (Ref ref) {
    ref.watch(projectionStateSettingsGenerationProvider);
    return ref.read(bridgeProvider).currentPeqProfile();
  },
  retry: (int retryCount, Object error) => null,
  name: 'audioPanelPeqProfile',
);

/// The settings generation alone, so the panel rebuilds on a save and not on every event.
final Provider<int> projectionStateSettingsGenerationProvider = Provider<int>(
  (Ref ref) => ref.watch(
    projectionProvider.select(
      (ProjectionState state) => state.snapshot?.settingsGeneration ?? 0,
    ),
  ),
  name: 'settingsGeneration',
);

/// The O4 panel's commands.
final class AudioPanelActions {
  AudioPanelActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  Future<bool> selectOutput(String device) =>
      _guard(() => _bridge.selectOutput(device), 'selectOutput');

  Future<bool> setReplayGain(ReplayGainMode mode) =>
      _guard(() => _bridge.setReplayGain(mode), 'setReplayGain');

  Future<bool> setCrossfadeSeconds(int seconds) =>
      _guard(() => _bridge.setCrossfadeSeconds(seconds), 'setCrossfadeSeconds');

  Future<bool> setEqEnabled(bool enabled) =>
      _guard(() => _bridge.setEqEnabled(enabled), 'setEqEnabled');

  Future<bool> refreshDevices() =>
      _guard(() => _bridge.refreshDevices(), 'refreshDevices');

  Future<bool> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      debugPrint('AudioPanelActions.$name failed: $error');
      return false;
    }
  }
}

/// The O4 panel commands.
final Provider<AudioPanelActions> audioPanelActionsProvider =
    Provider<AudioPanelActions>(
      AudioPanelActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'audioPanelActions',
    );
