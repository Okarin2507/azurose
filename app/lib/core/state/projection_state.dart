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
      noticeSeq = 0,
      lyrics = null,
      outputDeviceLost = null,
      undo = null,
      undoExpiredToken = null,
      playbackFailedTrackKey = null,
      playbackFailedDismissed = false,
      scanProgress = null,
      scanFinishedCancelled = null,
      lastScanPhase = null,
      missingTracks = null,
      tagSaved = null,
      tagSavedSeq = 0,
      lyricsBatchJobId = null,
      lyricsBatchProgress = null,
      lyricsBatchFinished = null,
      artistPictureChanged = null,
      listensVersion = 0,
      listensCount = null,
      recapDue = null,
      recapReady = null,
      listenImportDone = null,
      quitRequested = false,
      windowAction = null,
      windowActionSeq = 0,
      engineStopped = false,
      ytmAuth = YtmAuthState.signedOut,
      ytmResolving = null,
      ytmVideo = YtmVideoInfo.none,
      ytmCompiled = false;

  const ProjectionState.ready(
    AppSnapshot this.snapshot, {
    this.notice,
    this.noticeSeq = 0,
    this.lyrics,
    this.outputDeviceLost,
    this.undo,
    this.undoExpiredToken,
    this.playbackFailedTrackKey,
    this.playbackFailedDismissed = false,
    this.scanProgress,
    this.scanFinishedCancelled,
    this.lastScanPhase,
    this.missingTracks,
    this.tagSaved,
    this.tagSavedSeq = 0,
    this.lyricsBatchJobId,
    this.lyricsBatchProgress,
    this.lyricsBatchFinished,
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
    this.ytmAuth = YtmAuthState.signedOut,
    this.ytmResolving,
    this.ytmVideo = YtmVideoInfo.none,
    this.ytmCompiled = false,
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
      noticeSeq = 0,
      lyrics = null,
      outputDeviceLost = null,
      undo = null,
      undoExpiredToken = null,
      playbackFailedTrackKey = null,
      playbackFailedDismissed = false,
      scanProgress = null,
      scanFinishedCancelled = null,
      lastScanPhase = null,
      missingTracks = null,
      tagSaved = null,
      tagSavedSeq = 0,
      lyricsBatchJobId = null,
      lyricsBatchProgress = null,
      lyricsBatchFinished = null,
      artistPictureChanged = null,
      listensVersion = 0,
      listensCount = null,
      recapDue = null,
      recapReady = null,
      listenImportDone = null,
      quitRequested = false,
      windowAction = null,
      windowActionSeq = 0,
      engineStopped = true,
      ytmAuth = YtmAuthState.signedOut,
      ytmResolving = null,
      ytmVideo = YtmVideoInfo.none,
      ytmCompiled = false;

  const ProjectionState.failed(String this.error)
    : status = ProjectionStatus.failed,
      snapshot = null,
      notice = null,
      noticeSeq = 0,
      lyrics = null,
      outputDeviceLost = null,
      undo = null,
      undoExpiredToken = null,
      playbackFailedTrackKey = null,
      playbackFailedDismissed = false,
      scanProgress = null,
      scanFinishedCancelled = null,
      lastScanPhase = null,
      missingTracks = null,
      tagSaved = null,
      tagSavedSeq = 0,
      lyricsBatchJobId = null,
      lyricsBatchProgress = null,
      lyricsBatchFinished = null,
      artistPictureChanged = null,
      listensVersion = 0,
      listensCount = null,
      recapDue = null,
      recapReady = null,
      listenImportDone = null,
      quitRequested = false,
      windowAction = null,
      windowActionSeq = 0,
      engineStopped = false,
      ytmAuth = YtmAuthState.signedOut,
      ytmResolving = null,
      ytmVideo = YtmVideoInfo.none,
      ytmCompiled = false;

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

  /// The last observed scan phase (`discovering` / `scanning` / `covers` / `replaygain`),
  /// kept through the finished line so ReplayGain never mislabels itself as a library scan.
  final String? lastScanPhase;

  /// The last `Library::MissingTracks` (GAP-E5): the O9 banner shows until reviewed or
  /// dismissed. Null when the last scan found nothing missing.
  final MissingTracks? missingTracks;

  /// The latest `Tags::Saved` (O5), kept so a mounted editor can show its failures.
  final TagSaved? tagSaved;

  /// A monotonic counter bumped only by a `Tags::Saved` event. A save dialog compares it before
  /// and after its command, so an unrelated event can never complete a later save with the
  /// previous report.
  final int tagSavedSeq;

  /// The job id of the running (or most recently reported) lyrics batch, so a summary from an
  /// older run is never shown as this one's result.
  final int? lyricsBatchJobId;

  /// The running lyrics batch's latest progress, or null when none started (O6).
  final LyricsBatchProgress? lyricsBatchProgress;

  /// The last finished lyrics batch's summary, or null (O6).
  final LyricsBatchSummary? lyricsBatchFinished;

  /// The latest `ArtistPictureChanged` (GAP-B3), kept so a mounted artist page can apply the
  /// live picture without re-querying.
  final ArtistPictureChanged? artistPictureChanged;

  /// The last engine notice (errors, scan results, …) and a monotonic edge counter.
  final Notice? notice;
  final int noticeSeq;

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

  /// The YouTube Music sign-in state (`Snapshot` / `Ytm::AuthUpdated` / `Ytm::AuthImporting`).
  final YtmAuthState ytmAuth;

  /// The track key (`ytm:<videoId>`) currently resolving a stream, or null.
  final String? ytmResolving;

  /// The current YouTube Music track's music-video state.
  final YtmVideoInfo ytmVideo;

  /// Whether the engine was compiled with YouTube Music support.
  final bool ytmCompiled;

  /// Returns a ready copy with [missingTracks] cleared (the O9 banner's "Dismiss").
  ProjectionState withoutMissingTracks() => _copy(clearMissingTracks: true);

  /// Returns a ready copy with the five-second finished-scan line cleared.
  ProjectionState withScanFinishCleared() => _copy(clearScanFinished: true);

  /// Returns a ready copy with [playbackFailedDismissed] set to true.
  ProjectionState withPlaybackFailureDismissed() =>
      _copy(playbackFailedDismissed: true);

  /// One place that copies every ready field; new state fields must be added here or they
  /// would silently reset on a dismissal (WP5.6 review r1, finding 7).
  ProjectionState _copy({
    bool clearMissingTracks = false,
    bool clearScanFinished = false,
    bool? playbackFailedDismissed,
  }) => ProjectionState.ready(
    snapshot!,
    notice: notice,
    noticeSeq: noticeSeq,
    lyrics: lyrics,
    outputDeviceLost: outputDeviceLost,
    undo: undo,
    undoExpiredToken: undoExpiredToken,
    playbackFailedTrackKey: playbackFailedTrackKey,
    playbackFailedDismissed:
        playbackFailedDismissed ?? this.playbackFailedDismissed,
    scanProgress: scanProgress,
    scanFinishedCancelled: clearScanFinished ? null : scanFinishedCancelled,
    lastScanPhase: clearScanFinished ? null : lastScanPhase,
    missingTracks: clearMissingTracks ? null : missingTracks,
    tagSaved: tagSaved,
    tagSavedSeq: tagSavedSeq,
    lyricsBatchJobId: lyricsBatchJobId,
    lyricsBatchProgress: lyricsBatchProgress,
    lyricsBatchFinished: lyricsBatchFinished,
    artistPictureChanged: artistPictureChanged,
    listensVersion: listensVersion,
    listensCount: listensCount,
    recapDue: recapDue,
    recapReady: recapReady,
    listenImportDone: listenImportDone,
    quitRequested: quitRequested,
    windowAction: windowAction,
    windowActionSeq: windowActionSeq,
    engineStopped: engineStopped,
    ytmAuth: ytmAuth,
    ytmResolving: ytmResolving,
    ytmVideo: ytmVideo,
    ytmCompiled: ytmCompiled,
  );
}

/// Whether [event] updates anything the shell observes through a provider.
bool eventChangesProjectionState(ProjectionEvent event) =>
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
    event.missingTracks != null ||
    event.tagSaved != null ||
    event.lyricsBatchProgress != null ||
    event.lyricsBatchFinished != null ||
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
    event.discordStatus != null ||
    event.ytmAuth != null ||
    event.ytmAuthImporting != null ||
    event.ytmResolvingChanged ||
    event.ytmVideo != null;

/// Merges a `QueueChanged` event's queue with the snapshot's.
///
/// The event is authoritative for counts, the current ref and the upcoming
/// source start (WP5.4 review). Its source summary, when present
/// (`sourceKnown`), replaces the title/cursor wholesale — including a null
/// title (an untitled source must not inherit the previous source's name,
/// round 2); summaries the event omits preserve the snapshot's. A null current
/// ref clears the highlight.
QueueState mergeProjectionQueue(QueueState eventQueue, QueueState previous) =>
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

/// Computes the next `outputDeviceLost` alert after folding [event].
OutputDeviceLost? nextOutputDeviceLost(
  OutputDeviceLost? prev,
  ProjectionEvent event,
) {
  if (event.outputDeviceLost != null) {
    return event.outputDeviceLost;
  }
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
