/// The projection store (O-05): the UI's single copy of the engine state.
///
/// The attach protocol is the one from plan §3.2: subscribe to `events()` **first**, then take
/// `snapshot()`, apply it, and drop the buffered events whose `seq` is at or below the snapshot's
/// (the bridge buffers them for exactly this window). Every later event must carry the next
/// sequence number; a gap, or the bridge's `resync_skipped` marker, re-takes the snapshot instead
/// of guessing.
///
/// Position ticks never pass through a provider rebuild (§3.7 rule 8): they update
/// [playbackPositionProvider]'s `ValueNotifier`, which only the seek bar listens to.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Loading / ready / failed, as far as the shell cares.
enum ProjectionStatus { loading, ready, failed }

/// The projection store's state.
final class ProjectionState {
  const ProjectionState.loading()
    : status = ProjectionStatus.loading,
      snapshot = null,
      error = null,
      notice = null;

  const ProjectionState.ready(AppSnapshot this.snapshot, {this.notice})
    : status = ProjectionStatus.ready,
      error = null;

  const ProjectionState.failed(String this.error)
    : status = ProjectionStatus.failed,
      snapshot = null,
      notice = null;

  final ProjectionStatus status;
  final AppSnapshot? snapshot;
  final String? error;

  /// The last engine notice (errors, scan results, …); P5 renders them.
  final Notice? notice;
}

/// Applies the snapshot, then folds every event in sequence order.
final class ProjectionController extends Notifier<ProjectionState> {
  StreamSubscription<ProjectionEvent>? _subscription;
  final List<ProjectionEvent> _pending = <ProjectionEvent>[];
  int _appliedSeq = 0;
  bool _attaching = false;
  bool _resyncing = false;
  bool _disposed = false;

  @override
  ProjectionState build() {
    ref.onDispose(() {
      _disposed = true;
      unawaited(_subscription?.cancel());
      _subscription = null;
    });
    unawaited(_attach());
    return const ProjectionState.loading();
  }

  Future<void> _attach() async {
    if (_attaching) {
      return;
    }
    _attaching = true;
    final Bridge bridge = ref.read(bridgeProvider);
    _subscription = bridge.events().listen(_onEvent, onError: _onStreamError);
    await _takeSnapshot();
  }

  /// Re-attaches after a gap: the old stream is replaced and a fresh snapshot is taken.
  void _resync() {
    if (_resyncing || _disposed) {
      return;
    }
    _resyncing = true;
    _pending.clear();
    unawaited(_resubscribe());
  }

  Future<void> _resubscribe() async {
    final StreamSubscription<ProjectionEvent>? old = _subscription;
    _subscription = null;
    await old?.cancel();
    if (_disposed) {
      return;
    }
    _subscription = ref
        .read(bridgeProvider)
        .events()
        .listen(_onEvent, onError: _onStreamError);
    await _takeSnapshot();
  }

  Future<void> _takeSnapshot() async {
    try {
      final AppSnapshot snapshot = await ref.read(bridgeProvider).snapshot();
      if (_disposed) {
        return;
      }
      _appliedSeq = snapshot.seq;
      _resyncing = false;
      _setPosition(snapshot.playback.positionS);
      state = ProjectionState.ready(snapshot);
      _drainPending();
    } on Object catch (error) {
      if (_disposed) {
        return;
      }
      _resyncing = false;
      state = ProjectionState.failed(error.toString());
    }
  }

  void _drainPending() {
    while (_pending.isNotEmpty &&
        state.status == ProjectionStatus.ready &&
        !_resyncing) {
      final ProjectionEvent event = _pending.removeAt(0);
      // Events buffered before the snapshot that it already covers are exactly the ones the
      // bridge told us to drop (plan §3.2, step 2).
      if (event.seq != 0 && event.seq <= _appliedSeq) {
        continue;
      }
      _apply(event);
    }
  }

  void _onEvent(ProjectionEvent event) {
    if (state.status != ProjectionStatus.ready || _resyncing) {
      _pending.add(event);
      return;
    }
    _apply(event);
  }

  void _apply(ProjectionEvent event) {
    if (event.resyncRequired) {
      _resync();
      return;
    }
    // Sequence 0 is the bridge's own marker; real events always advance by one.
    if (event.seq != 0 && event.seq != _appliedSeq + 1) {
      _resync();
      return;
    }
    final AppSnapshot? snapshot = state.snapshot;
    if (snapshot == null) {
      _resync();
      return;
    }
    if (event.seq != 0) {
      _appliedSeq = event.seq;
    }

    final PlaybackState playback = snapshot.playback.copyWith(
      current: event.current,
      clearCurrent: event.currentChanged && event.current == null,
      playing: event.playing,
      durationS: event.durationS,
      buffering: event.buffering,
    );

    if (event.positionS != null) {
      _setPosition(event.positionS!);
    }

    // A position tick is the only change: it goes to the ValueNotifier above and stops here, so
    // no provider rebuild runs four times a second (§7.3 rule 4).
    if (!_changesState(event)) {
      return;
    }

    AudioState audio = snapshot.audio;
    final AudioPatch? patch = event.audio;
    if (patch != null) {
      audio = AudioState(
        volume: patch.volume ?? audio.volume,
        muted: patch.muted ?? audio.muted,
        outputLabel: patch.outputChanged
            ? patch.outputLabel
            : audio.outputLabel,
        isDirect: patch.isDirect ?? audio.isDirect,
        bitPerfectKind: patch.bitPerfectKind ?? audio.bitPerfectKind,
      );
    }

    state = ProjectionState.ready(
      snapshot.copyWith(
        seq: event.seq == 0 ? snapshot.seq : event.seq,
        playback: playback,
        queue: event.queue,
        audio: audio,
        libraryMeta: event.libraryMeta,
        settingsGeneration: event.settingsChanged
            ? snapshot.settingsGeneration + 1
            : null,
        collectionsGeneration: event.collectionsChanged
            ? snapshot.collectionsGeneration + 1
            : null,
        statsGeneration: event.statsChanged
            ? snapshot.statsGeneration + 1
            : null,
      ),
      notice: event.notice ?? state.notice,
    );
  }

  /// Whether an event updates anything the shell observes through a provider.
  bool _changesState(ProjectionEvent event) =>
      event.currentChanged ||
      event.playing != null ||
      event.durationS != null ||
      event.buffering != null ||
      event.queue != null ||
      event.audio != null ||
      event.libraryMeta != null ||
      event.settingsChanged ||
      event.collectionsChanged ||
      event.statsChanged ||
      event.notice != null;

  void _onStreamError(Object error) {
    if (_disposed) {
      return;
    }
    state = ProjectionState.failed(error.toString());
  }

  void _setPosition(double seconds) {
    ref.read(playbackPositionProvider).value = seconds;
  }
}

/// The projection store.
final NotifierProvider<ProjectionController, ProjectionState>
projectionProvider = NotifierProvider<ProjectionController, ProjectionState>(
  ProjectionController.new,
  // Engine commands are not idempotent: never retry them behind the user's back.
  retry: (int retryCount, Object error) => null,
  name: 'projection',
);

/// The snapshot once the store attached, or null while loading / after a failure.
final Provider<AppSnapshot?> snapshotProvider = Provider<AppSnapshot?>(
  (Ref ref) => ref.watch(projectionProvider).snapshot,
  name: 'snapshot',
);

/// The live playback position in seconds.
///
/// A `ValueNotifier` on purpose: the engine emits ticks up to four times a second, and rebuilding
/// the player bar for each is exactly what §7.3 rule 4 forbids.
final Provider<ValueNotifier<double>> playbackPositionProvider =
    Provider<ValueNotifier<double>>((Ref ref) {
      final ValueNotifier<double> notifier = ValueNotifier<double>(0);
      ref.onDispose(notifier.dispose);
      return notifier;
    }, name: 'playbackPosition');

/// The library generation; the album grid reloads when it changes.
final Provider<int> libraryGenerationProvider = Provider<int>(
  (Ref ref) => ref.watch(
    projectionProvider.select(
      (ProjectionState s) => s.snapshot?.libraryMeta.generation ?? 0,
    ),
  ),
  name: 'libraryGeneration',
);
