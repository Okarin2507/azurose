/// The projection store (O-05): the UI's single copy of the engine state.
///
/// The attach protocol is the bridge's one call: `events()` starts with a **snapshot item**, then
/// forwards only events with a higher `seq`; a lagging subscriber gets a `resync` item that
/// already carries the fresh snapshot. The store applies the snapshot, folds each event in `seq`
/// order, ignores items at or below the applied sequence, and re-subscribes on a gap (every
/// subscription starts with a snapshot, so no separate snapshot call exists).
///
/// Position ticks never pass through a provider rebuild (§3.7 rule 8): they update
/// [playbackPositionProvider]'s `ValueNotifier`, which only the seek bar listens to.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection_providers.dart';
import 'package:azurose/core/state/projection_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

export 'package:azurose/core/state/projection_providers.dart';
export 'package:azurose/core/state/projection_state.dart';

/// Applies the first snapshot item, then folds every event in sequence order.
final class ProjectionController extends Notifier<ProjectionState> {
  StreamSubscription<ProjectionEvent>? _subscription;

  /// Clears [ProjectionState.scanFinishedCancelled] five seconds after a scan
  /// finishes, so the banner's finished line expires even while Library is
  /// unmounted (the store outlives every page).
  Timer? _scanFinishTimer;
  int _appliedSeq = 0;
  bool _resyncing = false;
  bool _disposed = false;

  @override
  ProjectionState build() {
    ref.onDispose(() {
      _disposed = true;
      _scanFinishTimer?.cancel();
      _scanFinishTimer = null;
      unawaited(_subscription?.cancel());
      _subscription = null;
    });
    _subscribe();
    return const ProjectionState.loading();
  }

  void _subscribe() {
    _subscription = ref
        .read(bridgeProvider)
        .events()
        .listen(
          _onItem,
          onError: _onStreamError,
          onDone: _onStreamDone,
          cancelOnError: false,
        );
  }

  /// Re-subscribes after [ProjectionStatus.failed] (the error state's "Try again").
  ///
  /// Every subscription starts with a snapshot item, so the store is ready again as soon as it
  /// arrives; the old subscription is cancelled first.
  void reconnect() {
    if (_disposed) {
      return;
    }
    _scanFinishTimer?.cancel();
    _scanFinishTimer = null;
    state = const ProjectionState.loading();
    _resyncing = false;
    unawaited(_resubscribe());
  }

  void _onItem(ProjectionEvent item) {
    if (_disposed) {
      return;
    }
    // A terminal item can arrive before any snapshot: an early SIGTERM shut the engine down
    // before Dart attached. Remember the terminal state so the shutdown observer exits the app.
    if (item.kind == ProjectionEventKind.engineStopped ||
        (item.engineStopped && state.status != ProjectionStatus.ready)) {
      state = const ProjectionState.stopped();
      return;
    }
    if (item.kind == ProjectionEventKind.event) {
      _applyEvent(item);
      return;
    }
    // Snapshot and resync both carry the full state; a resync replaces what the store had.
    final AppSnapshot? snapshot = item.snapshot;
    if (snapshot == null) {
      // The bridge contract guarantees the payload; ignore a malformed item rather than crash.
      return;
    }
    _applySnapshot(snapshot);
  }

  void _applySnapshot(AppSnapshot snapshot) {
    _appliedSeq = snapshot.seq;
    _resyncing = false;
    _setPosition(snapshot.playback.positionS);
    // A resync's snapshot carries no lyrics: keep the announced doc only
    // when it belongs to the snapshot's current track, else it would show
    // for the wrong track until the engine reloads (WP5.4 review).
    final LyricsUpdated? lyrics =
        state.lyrics?.trackId != null &&
            state.lyrics!.trackId == snapshot.playback.current?.key
        ? state.lyrics
        : null;
    state = ProjectionState.ready(
      snapshot,
      notice: state.notice,
      lyrics: lyrics,
      undo: state.undo,
      // A failure recorded for another track is stale after a resync.
      playbackFailedTrackKey:
          state.playbackFailedTrackKey == snapshot.playback.current?.key
          ? state.playbackFailedTrackKey
          : null,
      playbackFailedDismissed:
          state.playbackFailedTrackKey == snapshot.playback.current?.key &&
          state.playbackFailedDismissed,
      // A snapshot carries no scan progress; a resync must not resurrect a stale banner.
      scanFinishedCancelled: state.scanFinishedCancelled,
      artistPictureChanged: state.artistPictureChanged,
      listensVersion: state.listensVersion,
      listensCount: state.listensCount,
      recapDue: state.recapDue,
      recapReady: state.recapReady,
      listenImportDone: state.listenImportDone,
      quitRequested: state.quitRequested,
      // A snapshot carries no window action: the last one (and its count) survives a
      // resync so the observer neither replays it nor loses the edge count.
      windowAction: state.windowAction,
      windowActionSeq: state.windowActionSeq,
      engineStopped: state.engineStopped,
    );
  }

  /// Re-subscribes after a gap: the new stream starts with a fresh snapshot item.
  void _resync() {
    if (_resyncing || _disposed) {
      return;
    }
    _resyncing = true;
    unawaited(_resubscribe());
  }

  Future<void> _resubscribe() async {
    final StreamSubscription<ProjectionEvent>? old = _subscription;
    _subscription = null;
    await old?.cancel();
    if (_disposed) {
      return;
    }
    _subscribe();
  }

  void _applyEvent(ProjectionEvent event) {
    // Events are folded only after the stream's snapshot item, and never across a re-subscribe:
    // the new stream's snapshot covers whatever was emitted during the hand-off.
    if (_resyncing || state.status != ProjectionStatus.ready) {
      return;
    }
    if (event.seq <= _appliedSeq) {
      // The snapshot already covers this event (or it is a duplicate).
      return;
    }
    if (event.seq != _appliedSeq + 1) {
      _resync();
      return;
    }
    final AppSnapshot snapshot = state.snapshot!;
    _appliedSeq = event.seq;
    if (event.scanProgress != null) {
      _scanFinishTimer?.cancel();
      _scanFinishTimer = null;
    } else if (event.scanFinishedCancelled != null) {
      _scheduleScanFinishClear();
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

    final bool quitRequested = state.quitRequested || event.quitRequested;
    final WindowAction? windowAction = event.windowAction ?? state.windowAction;
    final int windowActionSeq =
        state.windowActionSeq + (event.windowAction != null ? 1 : 0);
    final bool engineStopped = state.engineStopped || event.engineStopped;
    UndoAvailable? undo = state.undo;
    int? undoExpiredToken = state.undoExpiredToken;
    if (event.undo != null) {
      undo = event.undo;
      undoExpiredToken = null;
    }
    if (event.undoExpiredToken != null) {
      if (undo?.token == event.undoExpiredToken) {
        undo = null;
      }
      undoExpiredToken = event.undoExpiredToken;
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
        bitPerfectStatus: patch.outputChanged
            ? patch.bitPerfectStatus
            : audio.bitPerfectStatus,
        isDirect: patch.isDirect ?? audio.isDirect,
        bitPerfectKind: patch.bitPerfectKind ?? audio.bitPerfectKind,
        bitPerfectReasons: patch.bitPerfectReasons ?? audio.bitPerfectReasons,
      );
    }

    // Lyrics: a fresh `Lyrics::Updated` replaces the doc; a track change
    // clears it until the engine loads the new track's lyrics.
    final LyricsUpdated? lyrics = event.lyricsChanged
        ? event.lyrics
        : (event.currentChanged ? null : state.lyrics);

    // Playback-failure record (round 1) and its clearing (round 2, fix 1):
    // a fresh `playbackFailed` notice records the track current *now*
    // (the previous current when this same event already auto-advanced).
    // The record clears when the current track changes away from it, and
    // when `playing` goes true after the failure — the user pressed play
    // on the output-failed track and the retry started. Verified against
    // the engine: `activate_playing_track` emits playing:true when a
    // load *starts*, before any failure, so a failing attempt never sends
    // playing:true after its notice (`handle_output_failure` emits
    // playing:false; `skip_failed_track` advances or stops).
    String? failedKey = state.playbackFailedTrackKey;
    bool failedDismissed = state.playbackFailedDismissed;
    if (event.notice?.code == NoticeCode.playbackFailed) {
      failedKey = event.currentChanged
          ? snapshot.playback.current?.key
          : playback.current?.key;
      failedDismissed = false;
    } else if (failedKey != null &&
        (playback.current?.key != failedKey || event.playing == true)) {
      failedKey = null;
      failedDismissed = false;
    }

    state = ProjectionState.ready(
      snapshot.copyWith(
        seq: event.seq,
        playback: playback,
        queue: event.queue == null
            ? null
            : _mergeQueue(event.queue!, snapshot.queue),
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
        platform: snapshot.platform.copyWith(
          devices: event.devices,
          directStatus: event.directStatus,
          streamInfo: event.streamInfo,
          clearStreamInfo: event.streamInfoChanged && event.streamInfo == null,
          systemDark: event.systemDark,
          trayAvailable: event.trayAvailable,
          accent: event.accent,
          power: event.power,
          discordStatus: event.discordStatus,
        ),
      ),
      notice: event.notice ?? state.notice,
      playbackFailedTrackKey: failedKey,
      playbackFailedDismissed: failedDismissed,
      lyrics: lyrics,
      outputDeviceLost: _nextOutputDeviceLost(event),
      undo: undo,
      undoExpiredToken: undoExpiredToken,
      scanProgress:
          event.scanProgress ??
          (event.scanFinishedCancelled != null ? null : state.scanProgress),
      scanFinishedCancelled: event.scanProgress != null
          ? null
          : (event.scanFinishedCancelled ?? state.scanFinishedCancelled),
      artistPictureChanged:
          event.artistPictureChanged ?? state.artistPictureChanged,
      listensVersion: event.listensChanged?.version ?? state.listensVersion,
      listensCount: event.listensChanged?.count ?? state.listensCount,
      recapDue: event.recapDue ?? state.recapDue,
      recapReady: event.recapReady ?? state.recapReady,
      listenImportDone: event.listenImportDone ?? state.listenImportDone,
      quitRequested: quitRequested,
      windowAction: windowAction,
      windowActionSeq: windowActionSeq,
      engineStopped: engineStopped,
    );
  }

  OutputDeviceLost? _nextOutputDeviceLost(ProjectionEvent event) {
    if (event.outputDeviceLost != null) {
      return event.outputDeviceLost;
    }
    final OutputDeviceLost? prev = state.outputDeviceLost;
    if (prev == null) {
      return null;
    }
    // Clear once the user switches output, a direct path becomes active, or
    // the lost device reappears in DevicesUpdated (review WP5.16d I1).
    if (event.audio != null &&
        event.audio!.outputChanged &&
        (event.audio!.outputLabel != prev.deviceId ||
            event.audio!.isDirect == true)) {
      return null;
    }
    if (event.devices != null &&
        event.devices!.any((DeviceOption d) => d.id == prev.deviceId)) {
      return null;
    }
    return prev;
  }

  /// Expires the finished-scan line after five seconds (UX_SPEC §8.4), even
  /// if Library is unmounted meanwhile: the store owns the deadline, so
  /// returning to Library never resurrects an expired banner.
  void _scheduleScanFinishClear() {
    _scanFinishTimer?.cancel();
    _scanFinishTimer = Timer(const Duration(seconds: 5), () {
      _scanFinishTimer = null;
      if (_disposed || state.status != ProjectionStatus.ready) {
        return;
      }
      final ProjectionState current = state;
      if (current.scanFinishedCancelled == null) {
        return;
      }
      state = ProjectionState.ready(
        current.snapshot!,
        notice: current.notice,
        lyrics: current.lyrics,
        outputDeviceLost: current.outputDeviceLost,
        undo: current.undo,
        undoExpiredToken: current.undoExpiredToken,
        playbackFailedTrackKey: current.playbackFailedTrackKey,
        playbackFailedDismissed: current.playbackFailedDismissed,
        scanProgress: current.scanProgress,
        artistPictureChanged: current.artistPictureChanged,
        listensVersion: current.listensVersion,
        listensCount: current.listensCount,
        recapDue: current.recapDue,
        recapReady: current.recapReady,
        listenImportDone: current.listenImportDone,
        quitRequested: current.quitRequested,
        windowAction: current.windowAction,
        windowActionSeq: current.windowActionSeq,
        engineStopped: current.engineStopped,
      );
    });
  }

  /// Whether an event updates anything the shell observes through a provider.
  bool _changesState(ProjectionEvent event) =>
      event.currentChanged ||
      event.playing != null ||
      event.durationS != null ||
      event.buffering != null ||
      event.queue != null ||
      event.lyricsChanged ||
      event.audio != null ||
      event.libraryMeta != null ||
      event.scanProgress != null ||
      event.scanFinishedCancelled != null ||
      event.artistPictureChanged != null ||
      event.settingsChanged ||
      event.collectionsChanged ||
      event.statsChanged ||
      event.listensChanged != null ||
      event.recapDue != null ||
      event.recapReady != null ||
      event.listenImportDone != null ||
      event.notice != null ||
      event.outputDeviceLost != null ||
      event.undo != null ||
      event.undoExpiredToken != null ||
      event.quitRequested ||
      event.windowAction != null ||
      event.engineStopped ||
      event.devices != null ||
      event.directStatus != null ||
      event.streamInfoChanged ||
      event.accent != null ||
      event.systemDark != null ||
      event.trayAvailable != null ||
      event.power != null ||
      event.discordStatus != null;

  void _onStreamError(Object error) {
    if (_disposed || state.engineStopped) {
      return;
    }
    _resyncing = false;
    state = ProjectionState.failed(error.toString());
  }

  /// The bridge's stream ended without `ShutdownComplete` (the engine crashed or the FFI stream
  /// broke). A clean shutdown sets [ProjectionState.engineStopped] first, so it is not an error.
  void _onStreamDone() {
    if (_disposed || state.engineStopped) {
      return;
    }
    _resyncing = false;
    state = const ProjectionState.failed('the engine event stream ended');
  }

  /// Merges a `QueueChanged` event's queue with the snapshot's.
  ///
  /// The event is authoritative for counts, the current ref and the
  /// upcoming source start (WP5.4 review). Its source summary, when
  /// present (`sourceKnown`), replaces the title/cursor wholesale —
  /// including a null title (an untitled source must not inherit the
  /// previous source's name, round 2); summaries the event omits preserve
  /// the snapshot's. A null current ref clears the highlight.
  QueueState _mergeQueue(QueueState eventQueue, QueueState previous) =>
      eventQueue.copyWith(
        sourceTitle:
            eventQueue.sourceTitle ??
            (eventQueue.sourceKnown ? null : previous.sourceTitle),
        clearSourceTitle:
            eventQueue.sourceKnown && eventQueue.sourceTitle == null,
        sourceCursor: eventQueue.sourceCursor ?? previous.sourceCursor,
        upcomingSourceStart: eventQueue.upcomingSourceStart,
        sourceKnown: eventQueue.sourceKnown || previous.sourceKnown,
        currentRef: eventQueue.currentRef,
        clearCurrentRef: eventQueue.currentRef == null,
      );

  /// Dismisses the playback-failure surface for the currently recorded
  /// failed track (WP5.3 review round 1). Kept in store state so closing
  /// and reopening the player cannot resurrect it; a new failure (new
  /// notice) resets it in [_applyEvent].
  void dismissPlaybackFailure() {
    final ProjectionState current = state;
    if (current.status != ProjectionStatus.ready ||
        current.playbackFailedTrackKey == null ||
        current.playbackFailedDismissed) {
      return;
    }
    state = ProjectionState.ready(
      current.snapshot!,
      notice: current.notice,
      lyrics: current.lyrics,
      outputDeviceLost: current.outputDeviceLost,
      undo: current.undo,
      undoExpiredToken: current.undoExpiredToken,
      playbackFailedTrackKey: current.playbackFailedTrackKey,
      playbackFailedDismissed: true,
      scanProgress: current.scanProgress,
      scanFinishedCancelled: current.scanFinishedCancelled,
      artistPictureChanged: current.artistPictureChanged,
      quitRequested: current.quitRequested,
      engineStopped: current.engineStopped,
    );
  }

  /// Applies [token]; the engine answers with `UndoExpired`.
  Future<void> undo(int token) async {
    try {
      await ref.read(bridgeProvider).undo(token);
    } on Object catch (error) {
      debugPrint('ProjectionController.undo failed: $error');
    }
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
