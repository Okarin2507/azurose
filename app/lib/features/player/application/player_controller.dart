/// Transport commands for the player surfaces.
///
/// The only layer that talks to the bridge on behalf of the player (§3.8 Dart rule 2): widgets
/// read the projection store and call this controller, never `Bridge` directly.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Sends transport commands and keeps the seek notifier in sync with the engine.
final class PlayerController {
  PlayerController(this._ref);

  /// UX_SPEC §7.1: seek ±10 s.
  static const double seekStepS = 10;

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Play / pause (`Transport::TogglePlayPause`).
  Future<void> togglePlayPause() =>
      _guard(_bridge.togglePlayPause, 'togglePlayPause');

  /// Plays one album in stored order (`Transport::PlaySource { source: Album }`).
  Future<void> playAlbum(String albumKey) =>
      _guard(() => _bridge.playAlbum(albumKey), 'playAlbum');

  /// Next track (`Transport::Next`).
  Future<void> next() => _guard(_bridge.next, 'next');

  /// Previous track (`Transport::Previous`).
  Future<void> previous() => _guard(_bridge.previous, 'previous');

  /// Shuffle toggle (`Transport::ToggleShuffle`).
  Future<void> toggleShuffle() =>
      _guard(_bridge.toggleShuffle, 'toggleShuffle');

  /// Repeat cycle Off → All → One (`Transport::CycleRepeat`).
  Future<void> cycleRepeat() => _guard(_bridge.cycleRepeat, 'cycleRepeat');

  /// Mute toggle (`Audio::ToggleMute`).
  Future<void> toggleMute() => _guard(_bridge.toggleMute, 'toggleMute');

  /// Seeks to an absolute position; the bar moves at once and the engine confirms.
  Future<void> seek(double seconds) async {
    final AppSnapshot? snapshot = _ref.read(snapshotProvider);
    final double duration = snapshot?.playback.durationS ?? 0;
    final double target = clampDouble(
      seconds,
      0,
      duration > 0 ? duration : double.infinity,
    );
    _ref.read(playbackPositionProvider).value = target;
    await _guard(() => _bridge.seek(target), 'seek');
  }

  /// `Shift+←` / `Shift+→` and their tier-2 chords.
  Future<void> seekBy(double deltaS) =>
      seek(_ref.read(playbackPositionProvider).value + deltaS);

  /// Sets the linear volume (`0.0..=1.0`).
  Future<void> setVolume(double volume) =>
      _guard(() => _bridge.setVolume(clampDouble(volume, 0, 1)), 'setVolume');

  Future<void> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
    } on Object catch (error) {
      // A failed engine command must not crash the UI; P5 surfaces it as a notice/toast.
      debugPrint('PlayerController.$name failed: $error');
    }
  }
}

/// The player controller.
final Provider<PlayerController> playerControllerProvider =
    Provider<PlayerController>(PlayerController.new, name: 'playerController');

/// Whether the full player's cover slot shows the music-video-capable surface
/// (available, loading or shown). False keeps the existing cover widget tree
/// exactly, so the player goldens are untouched when YTM video is absent.
final Provider<bool> ytmVideoSurfaceVisibleProvider = Provider<bool>(
  (Ref ref) => ref.watch(
    projectionProvider.select(
      (ProjectionState state) =>
          state.ytmVideo.available ||
          state.ytmVideo.shown ||
          state.ytmVideo.loading,
    ),
  ),
  name: 'ytmVideoSurfaceVisible',
);
