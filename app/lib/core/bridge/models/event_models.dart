/// One item of the bridge's attach stream, in the app's own vocabulary.
library;

import 'package:azurose/core/bridge/models/bridge_models.dart';
import 'package:azurose/core/bridge/models/lyrics_models.dart';
import 'package:azurose/core/bridge/models/online_models.dart';
import 'package:azurose/core/bridge/models/stats_models.dart';

/// A `Notice` the engine raised (errors, scan results, …).
final class Notice {
  const Notice({
    required this.level,
    required this.text,
    this.code,
    this.params = const <NoticeParam>[],
  });

  final NoticeLevel level;

  /// The English fallback text (the CLI/log wording); localize via [code]/[params] instead.
  final String text;

  /// The stable code (GAP-E6) naming this notice, or null when it carries none.
  final NoticeCode? code;

  /// Named parameters for the coded message (GAP-E6), e.g. `count` or `device_name`.
  final List<NoticeParam> params;

  /// The value of parameter [key], or null when the notice does not carry it.
  String? param(String key) {
    for (final NoticeParam param in params) {
      if (param.key == key) {
        return param.value;
      }
    }
    return null;
  }
}

/// One named parameter of a coded [Notice] (GAP-E6).
final class NoticeParam {
  const NoticeParam({required this.key, required this.value});

  final String key;
  final String value;
}

/// The stable code of a coded notice (GAP-E6), mirroring the engine's `NoticeCode`.
///
/// The snackbar layer switches on this and substitutes [Notice.params] into its ARB string;
/// `text` remains available for hosts that do not localize yet.
enum NoticeCode {
  scanFinished,
  scanFailed,
  scanCancelled,
  scanInProgress,
  missingTracks,
  libraryError,
  replayGainFinished,
  replayGainCancelled,
  replayGainFailed,
  replayGainNotAvailable,
  replayGainEmpty,
  replayGainAlbumNotFound,
  replayGainStarted,
  lyricsSaved,
  lyricsNotSaved,
  lyricsBatchFinished,
  lyricsBatchCancelled,
  coverSet,
  coverFailed,
  artistPictureSet,
  artistPictureReset,
  artistPictureRefreshed,
  artistPictureNotFound,
  artistPictureFailed,
  artistPicturesCleared,
  backupExported,
  playlistExported,
  exportFailed,
  backupImported,
  playlistImported,
  importFailed,
  importEmpty,
  importInProgress,
  playlistDeleted,
  outputDeviceLost,
  outputSwitchFailed,
  audioEngineFailed,
  playbackFailed,
  crossfadeFailed,
  directVolumeLocked,
  tracksQueued,
  tagsSaved,
  tagsSaveFailed,
  listensImported,
  listensExported,
  listensImportFailed,
}

/// The selected output device that disappeared mid-playback (GAP-E9, UX_SPEC §8.1).
final class OutputDeviceLost {
  const OutputDeviceLost({required this.deviceId, required this.deviceName});

  final String deviceId;
  final String deviceName;
}

/// Severity of a [Notice].
enum NoticeLevel { info, success, warn, error }

/// One `Library::MissingTracks` event (GAP-E5, O9): the last scan found tracks that are gone.
final class MissingTracks {
  const MissingTracks({required this.count, required this.roots});

  /// How many tracks the scan could not find.
  final int count;

  /// The roots to rescan when the user prunes; a root that is a whole removed drive is why
  /// the dialog must offer "Keep" (ADR 0001 C2).
  final List<String> roots;
}

/// One `Library::ScanProgress` event (UX_SPEC §8.4): the scan banner's counts.
final class ScanProgress {
  const ScanProgress({
    required this.phase,
    required this.scanned,
    required this.total,
  });

  /// The engine's phase name (`scanning`, `replaygain`, …), shown as a data label.
  final String phase;
  final int scanned;
  final int total;
}

/// One `Tags::Saved` event (O5): what the tag writer wrote and what it could not.
final class TagSaved {
  const TagSaved({required this.written, required this.failed, this.firstPath});

  /// Files the writer changed.
  final int written;

  /// Per-file failure lines (`name: message`), listed in the editor, never a toast.
  final List<String> failed;

  /// The first file the event names, for the editor's own match.
  final String? firstPath;
}

/// What one [ProjectionEvent] item is.
///
/// Read [ProjectionEvent.kind] first, exactly like the bridge's own item kind.
enum ProjectionEventKind {
  /// One sequenced engine event; the payload fields of [ProjectionEvent] are set.
  event,

  /// The stream's first item: apply [ProjectionEvent.snapshot] before folding any event.
  snapshot,

  /// The subscriber lagged; the bridge already re-attached and the item carries the fresh
  /// snapshot. Apply it and continue with the events that follow.
  resync,

  /// The engine stopped before this subscription could attach: there is no state, only the
  /// terminal shutdown result. The app exits through its normal shutdown path.
  engineStopped,
}

/// One item of the attach stream, in the app's own vocabulary.
///
/// For [ProjectionEventKind.event] every payload field is optional: an event carries only the
/// domain it belongs to. `seq` is the engine's sequence number. A snapshot or resync item carries
/// the full state in [snapshot] and its `seq`; the payload fields are then unused.
final class ProjectionEvent {
  const ProjectionEvent({
    this.kind = ProjectionEventKind.event,
    required this.seq,
    this.snapshot,
    this.resyncSkipped,
    this.current,
    this.currentChanged = false,
    this.playing,
    this.durationS,
    this.buffering,
    this.positionS,
    this.queue,
    this.lyrics,
    this.lyricsChanged = false,
    this.audio,
    this.libraryMeta,
    this.scanProgress,
    this.scanFinishedCancelled,
    this.missingTracks,
    this.tagSaved,
    this.lyricsBatchProgress,
    this.lyricsBatchFinished,
    this.artistPictureChanged,
    this.settingsChanged = false,
    this.collectionsChanged = false,
    this.statsChanged = false,
    this.listensChanged,
    this.recapDue,
    this.recapReady,
    this.listenImportDone,
    this.notice,
    this.outputDeviceLost,
    this.undo,
    this.undoExpiredToken,
    this.quitRequested = false,
    this.windowAction,
    this.engineStopped = false,
    this.devices,
    this.directStatus,
    this.streamInfo,
    this.streamInfoChanged = false,
    this.accent,
    this.systemDark,
    this.trayAvailable,
    this.power,
    this.discordStatus,
    this.ytmAuth,
    this.ytmAuthImporting,
    this.ytmResolvingChanged = false,
    this.ytmResolving,
    this.ytmVideo,
  });

  /// An attach stream's first item.
  ProjectionEvent.snapshot(AppSnapshot snapshot)
    : this(
        kind: ProjectionEventKind.snapshot,
        seq: snapshot.seq,
        snapshot: snapshot,
      );

  /// The re-attach marker; [snapshot] is the fresh state and [skipped] the dropped event count.
  ProjectionEvent.resync(AppSnapshot snapshot, {required int skipped})
    : this(
        kind: ProjectionEventKind.resync,
        seq: snapshot.seq,
        snapshot: snapshot,
        resyncSkipped: skipped,
      );

  final ProjectionEventKind kind;
  final int seq;

  /// The full state on a snapshot or resync item.
  final AppSnapshot? snapshot;

  /// Resync: how many events the bridge's buffer dropped before the re-attach.
  final int? resyncSkipped;

  /// Set when the current track changed; [current] is then null for "stopped".
  final bool currentChanged;
  final Track? current;
  final bool? playing;
  final double? durationS;
  final bool? buffering;

  /// A position tick; it goes to the `ValueNotifier`, never through a provider rebuild.
  final double? positionS;

  final QueueState? queue;

  /// `Lyrics::Updated` (WP5.4). [lyricsChanged] distinguishes "no lyrics
  /// event" from "the current track's lyrics are now null" ([lyrics] null).
  final LyricsUpdated? lyrics;
  final bool lyricsChanged;

  final AudioPatch? audio;
  final LibraryMeta? libraryMeta;

  /// `Library::ScanProgress`: a scan is running with these counts (UX_SPEC §8.4).
  final ScanProgress? scanProgress;

  /// `Library::ScanFinished`: true when the scan was cancelled; null when no scan finished.
  final bool? scanFinishedCancelled;

  /// `Library::MissingTracks` (GAP-E5): the last scan found tracks that are gone; the O9 banner
  /// shows until the user reviews or dismisses it.
  final MissingTracks? missingTracks;

  /// `Tags::Saved` (O5): the tag editor lists its failures.
  final TagSaved? tagSaved;

  /// `Lyrics::BatchProgress` / `BatchFinished` (O6): the lyrics batch surface's live state.
  final LyricsBatchProgress? lyricsBatchProgress;
  final LyricsBatchSummary? lyricsBatchFinished;

  /// `Library::ArtistPictureChanged` (GAP-B3): the picture resolved for one artist now.
  final ArtistPictureChanged? artistPictureChanged;
  final bool settingsChanged;
  final bool collectionsChanged;
  final bool statsChanged;

  /// `History::ListensChanged` (WP5.7): the listening history changed; stats surfaces
  /// reload their summary.
  final ListensChanged? listensChanged;

  /// `History::RecapDue` (WP5.7): a monthly/yearly recap should be offered now.
  final RecapPeriod? recapDue;

  /// `History::RecapReady` (WP5.7): a `ComputeRecap` request finished; the summary is read
  /// with the recap query.
  final RecapReady? recapReady;

  /// `History::ListenImportDone` (WP5.7): a history import finished, with its report.
  final ListenImportDone? listenImportDone;

  final Notice? notice;

  /// `Audio::OutputDeviceLost` (GAP-E9): the selected device vanished mid-playback.
  final OutputDeviceLost? outputDeviceLost;

  /// `Engine::UndoAvailable`: a new undo slot is open.
  final UndoAvailable? undo;

  /// `Engine::UndoExpired`: this token can no longer be undone.
  final int? undoExpiredToken;

  /// `WindowCommand(Quit)`: the engine (or the tray / media session) asks the host to close.
  ///
  /// The engine may already be shutting down: send `Engine::Shutdown` if it has not been sent,
  /// then wait for [engineStopped] before ending the process.
  final bool quitRequested;

  /// `Platform::WindowCommand(action)`: every window request, including Raise / Toggle /
  /// ToggleMiniPlayer (WP5.8). [quitRequested] stays as the Quit shorthand the shutdown
  /// observer has always read; the projection store numbers each action so a repeated
  /// Raise is a fresh edge, not a state that merely stays true.
  final WindowAction? windowAction;

  /// `Engine::ShutdownComplete`: the coordinator flushed the session, listens and settings and
  /// every bridge call now fails with `EngineClosed`. The process may exit cleanly.
  final bool engineStopped;

  /// `Audio::DevicesUpdated`: the new output device list.
  final List<DeviceOption>? devices;

  /// `Audio::DirectStatus`: the output chip data of the current audio path.
  final DirectStatus? directStatus;

  /// `Audio::StreamInfoUpdated`: the new stream info; [streamInfoChanged]
  /// distinguishes "cleared" (null value) from "not a stream event".
  final StreamInfo? streamInfo;
  final bool streamInfoChanged;

  /// `Transport::AccentPaletteChanged`: the cover accent for [AccentState.trackId].
  final AccentState? accent;

  /// `Platform::SystemColorScheme`: the desktop prefers dark.
  final bool? systemDark;

  /// `Platform::TrayAvailable`.
  final bool? trayAvailable;

  /// `Platform::PowerTierChanged`.
  final PowerTier? power;

  /// `Platform::DiscordRpcStatus`.
  final DiscordRpcStatus? discordStatus;

  /// `Ytm::AuthUpdated`: the new YouTube Music sign-in state.
  final YtmAuthState? ytmAuth;

  /// `Ytm::AuthImporting`: a cookie import started/finished.
  final bool? ytmAuthImporting;

  /// `Ytm::Resolving`: [ytmResolvingChanged] distinguishes "cleared" from "not a resolving event".
  final String? ytmResolving;
  final bool ytmResolvingChanged;

  /// `Ytm::VideoState`: the current track's music-video state.
  final YtmVideoInfo? ytmVideo;
}
