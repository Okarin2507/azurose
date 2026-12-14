/// Projection store status and immutable state snapshot.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// Loading / ready / stopped / failed, as far as the shell cares.
enum ProjectionStatus { loading, ready, stopped, failed }

/// The projection store's state.
final class ProjectionState {
  const ProjectionState.loading()
    : status = ProjectionStatus.loading,
      snapshot = null,
      error = null,
      notice = null,
      lyrics = null,
      outputDeviceLost = null,
      undo = null,
      undoExpiredToken = null,
      playbackFailedTrackKey = null,
      playbackFailedDismissed = false,
      scanProgress = null,
      scanFinishedCancelled = null,
      artistPictureChanged = null,
      listensVersion = 0,
      listensCount = null,
      recapDue = null,
      recapReady = null,
      listenImportDone = null,
      quitRequested = false,
      windowAction = null,
      windowActionSeq = 0,
      engineStopped = false;

  const ProjectionState.ready(
    AppSnapshot this.snapshot, {
    this.notice,
    this.lyrics,
    this.outputDeviceLost,
    this.undo,
    this.undoExpiredToken,
    this.playbackFailedTrackKey,
    this.playbackFailedDismissed = false,
    this.scanProgress,
    this.scanFinishedCancelled,
    this.artistPictureChanged,
    this.listensVersion = 0,
    this.listensCount,
    this.recapDue,
    this.recapReady,
    this.listenImportDone,
    this.quitRequested = false,
    this.windowAction,
    this.windowActionSeq = 0,
    this.engineStopped = false,
  }) : status = ProjectionStatus.ready,
       error = null;

  /// The engine stopped before a snapshot arrived (an early SIGTERM before Dart attached).
  ///
  /// There is no state to show; the app's shutdown observer sees [engineStopped] and exits. This
  /// is deliberately not [failed]: nothing broke and retrying cannot revive the engine.
  const ProjectionState.stopped()
    : status = ProjectionStatus.stopped,
      snapshot = null,
      error = null,
      notice = null,
      lyrics = null,
      outputDeviceLost = null,
      undo = null,
      undoExpiredToken = null,
      playbackFailedTrackKey = null,
      playbackFailedDismissed = false,
      scanProgress = null,
      scanFinishedCancelled = null,
      artistPictureChanged = null,
      listensVersion = 0,
      listensCount = null,
      recapDue = null,
      recapReady = null,
      listenImportDone = null,
      quitRequested = false,
      windowAction = null,
      windowActionSeq = 0,
      engineStopped = true;

  const ProjectionState.failed(String this.error)
    : status = ProjectionStatus.failed,
      snapshot = null,
      notice = null,
      lyrics = null,
      outputDeviceLost = null,
      undo = null,
      undoExpiredToken = null,
      playbackFailedTrackKey = null,
      playbackFailedDismissed = false,
      scanProgress = null,
      scanFinishedCancelled = null,
      artistPictureChanged = null,
      listensVersion = 0,
      listensCount = null,
      recapDue = null,
      recapReady = null,
      listenImportDone = null,
      quitRequested = false,
      windowAction = null,
      windowActionSeq = 0,
      engineStopped = false;

  final ProjectionStatus status;
  final AppSnapshot? snapshot;
  final String? error;

  /// The current track's lyrics as last announced (`Lyrics::Updated`, WP5.4).
  ///
  /// Null until the engine loads lyrics for the current track; a [LyricsUpdated]
  /// with a null doc means "loaded, and there are none". Cleared when the
  /// current track changes, so a stale doc never shows for the wrong track.
  final LyricsUpdated? lyrics;

  /// The running scan's latest progress, or null when no scan is running (UX_SPEC §8.4).
  final ScanProgress? scanProgress;

  /// Whether the last finished scan was cancelled; null when no scan has finished (or a new
  /// scan is running).
  final bool? scanFinishedCancelled;

  /// The latest `ArtistPictureChanged` (GAP-B3), kept so a mounted artist page can apply the
  /// live picture without re-querying.
  final ArtistPictureChanged? artistPictureChanged;

  /// The last engine notice (errors, scan results, …); P5 renders them.
  final Notice? notice;

  /// The last output device lost mid-playback (GAP-E9); §8.1 renders it until the user
  /// picks another output, a direct path becomes active, or the device reappears.
  final OutputDeviceLost? outputDeviceLost;

  /// The live undo slot, if any; cleared by `UndoExpired`.
  final UndoAvailable? undo;

  /// The last token the engine expired, for the snackbar coordinator.
  final int? undoExpiredToken;

  /// The track key that was current when the last `playbackFailed` notice
  /// arrived (WP5.3 review round 1). The engine auto-advances past a
  /// failed track, so the failure surface shows only while this key is
  /// still current — never over the healthy next track.
  final String? playbackFailedTrackKey;

  /// Whether the user dismissed the playback-failure surface for
  /// [playbackFailedTrackKey] (stored here, not in widget state, so
  /// closing and reopening the player does not resurrect it).
  final bool playbackFailedDismissed;

  /// The listening-history store version (`History::ListensChanged`, WP5.7); stats
  /// surfaces reload their summary when it changes.
  final int listensVersion;

  /// The history store length from the last `ListensChanged`, or null before the first.
  final int? listensCount;

  /// The latest `History::RecapDue` period (WP5.7), kept until a newer due replaces it;
  /// the Stats surface decides whether it is still unseen.
  final RecapPeriod? recapDue;

  /// The latest `History::RecapReady` (WP5.7): a compute request finished; the summary is
  /// read with the recap query.
  final RecapReady? recapReady;

  /// The latest `History::ListenImportDone` (WP5.7), kept so a mounted Stats page can
  /// show the import report and clear its importing banner.
  final ListenImportDone? listenImportDone;

  /// The engine asked the host to close (`WindowCommand(Quit)`).
  final bool quitRequested;

  /// The last window request (`Platform::WindowCommand`, WP5.8) and how many have been
  /// applied: a repeated Raise must stay a fresh edge for the shutdown observer, so it
  /// compares [windowActionSeq] instead of the action itself. A snapshot carries no
  /// window action and preserves both fields.
  final WindowAction? windowAction;
  final int windowActionSeq;

  /// The engine finished its shutdown and wrote the session files (`ShutdownComplete`).
  final bool engineStopped;
}
