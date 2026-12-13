/// The app-side face of the Rust bridge.
///
/// This file is the only place outside `core/bridge/frb_bridge.dart` that knows what the
/// projection store (O-05) and the widgets consume; it holds plain immutable models and an
/// interface, never a generated `src/rust` type (§3.8 Dart rule 1). The frb implementation maps
/// DTOs here, and tests implement the same interface with a fake.
library;

/// The audio backend the bridge built at `init`.
enum BridgeBackend {
  /// The real desktop backend (`libmpv`, Direct ALSA, the PipeWire bridge).
  mpv,

  /// The silent backend: no audio, deterministic, used by tests.
  silent,
}

/// What `Bridge.init` produced.
final class BridgeInfo {
  const BridgeInfo({
    required this.appDir,
    required this.backend,
    required this.reused,
  });

  /// The app data directory this process reads and writes.
  final String appDir;
  final BridgeBackend backend;

  /// The engine was already running and this call returned it.
  final bool reused;
}

/// One track, as much as the app needs to draw it.
final class Track {
  const Track({
    required this.key,
    required this.title,
    required this.artist,
    required this.album,
    required this.durationS,
  });

  /// `Track.id`: the absolute file path for local files. Engine commands take it back.
  final String key;
  final String title;
  final String artist;
  final String album;
  final double durationS;
}

/// One row of a track list (album detail, and later the Tracks tab and playlists).
final class TrackRow {
  const TrackRow({
    required this.key,
    required this.title,
    required this.artist,
    required this.album,
    required this.durationS,
    required this.trackNumber,
    required this.discNumber,
  });

  /// `Track.id`: the absolute file path for local files. Engine commands take it back.
  final String key;
  final String title;
  final String artist;
  final String album;
  final double durationS;
  final int trackNumber;
  final int discNumber;
}

/// One page of a track list.
final class TrackPage {
  const TrackPage({
    required this.items,
    required this.offset,
    required this.total,
    required this.generation,
  });

  final List<TrackRow> items;
  final int offset;

  /// Rows in the whole list before `offset`/`limit`.
  final int total;
  final int generation;
}

/// Repeat mode of the playback source.
enum RepeatMode { off, all, one }

/// The kind of source [Bridge.playTracks] starts (the engine's `SourceKind`).
enum PlaySourceKind {
  album,
  artist,
  playlist,
  liked,
  smartPlaylist,
  search,
  library,
}

/// A queue row's section (the engine's two-section queue, O-15).
enum QueueSection { playNext, source }

/// What [Bridge.clearQueue] clears.
///
/// `upcoming` arrives with WP5.16a (GAP-E3); the coordinator merges it into
/// phase/p5 after this WP, and the catalogue then exposes the queue entries
/// that need it.
enum QueueClearScope { all, playNext, source }

/// The playback state the player bar and the projection store fold events into.
final class PlaybackState {
  const PlaybackState({
    this.current,
    required this.playing,
    required this.positionS,
    required this.durationS,
    required this.buffering,
  });

  final Track? current;
  final bool playing;

  /// The position the snapshot was taken at; live ticks go to the position notifier.
  final double positionS;
  final double durationS;
  final bool buffering;

  PlaybackState copyWith({
    Track? current,
    bool clearCurrent = false,
    bool? playing,
    double? positionS,
    double? durationS,
    bool? buffering,
  }) => PlaybackState(
    current: clearCurrent ? null : (current ?? this.current),
    playing: playing ?? this.playing,
    positionS: positionS ?? this.positionS,
    durationS: durationS ?? this.durationS,
    buffering: buffering ?? this.buffering,
  );
}

/// Counts and cursors of the two-section queue; never the list itself (§8).
final class QueueState {
  const QueueState({
    required this.revision,
    required this.playNextLen,
    required this.sourceLen,
    required this.playNextPos,
    required this.shuffle,
    required this.repeat,
    required this.canNext,
    required this.canPrevious,
  });

  final int revision;
  final int playNextLen;
  final int sourceLen;
  final int playNextPos;
  final bool shuffle;
  final RepeatMode repeat;
  final bool canNext;
  final bool canPrevious;
}

/// Whether the device receives the signal unchanged (UX_SPEC §2.4, output chip).
enum BitPerfect { unknown, perfect, direct, notPerfect, inactive }

/// The audio state, as far as the player bar needs it.
final class AudioState {
  const AudioState({
    required this.volume,
    required this.muted,
    this.outputLabel,
    this.bitPerfectStatus,
    required this.isDirect,
    required this.bitPerfectKind,
  });

  final double volume;
  final bool muted;

  /// The output device's display name, from the snapshot and `Audio::DirectStatusUpdated`.
  final String? outputLabel;

  /// The bit-perfect verdict text of the current stream, when the engine reported one.
  ///
  /// Separate from [outputLabel]: the device name and the verdict are two different things, and a
  /// verdict event must not overwrite the device with its sentence. P5 renders it in the chip.
  final String? bitPerfectStatus;
  final bool isDirect;
  final BitPerfect bitPerfectKind;
}

/// Library counts and generation.
final class LibraryMeta {
  const LibraryMeta({
    required this.generation,
    required this.albumCount,
    required this.trackCount,
    required this.restoredFromBackup,
  });

  final int generation;
  final int albumCount;
  final int trackCount;
  final bool restoredFromBackup;
}

/// The attach state: everything a fresh UI needs, with `seq` (plan §3.2).
final class AppSnapshot {
  const AppSnapshot({
    required this.seq,
    required this.playback,
    required this.queue,
    required this.audio,
    required this.libraryMeta,
    required this.settingsGeneration,
    required this.collectionsGeneration,
    required this.statsGeneration,
  });

  final int seq;
  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final LibraryMeta libraryMeta;
  final int settingsGeneration;
  final int collectionsGeneration;
  final int statsGeneration;

  AppSnapshot copyWith({
    int? seq,
    PlaybackState? playback,
    QueueState? queue,
    AudioState? audio,
    LibraryMeta? libraryMeta,
    int? settingsGeneration,
    int? collectionsGeneration,
    int? statsGeneration,
  }) => AppSnapshot(
    seq: seq ?? this.seq,
    playback: playback ?? this.playback,
    queue: queue ?? this.queue,
    audio: audio ?? this.audio,
    libraryMeta: libraryMeta ?? this.libraryMeta,
    settingsGeneration: settingsGeneration ?? this.settingsGeneration,
    collectionsGeneration: collectionsGeneration ?? this.collectionsGeneration,
    statsGeneration: statsGeneration ?? this.statsGeneration,
  );
}

/// A partial audio-state update from one audio event.
final class AudioPatch {
  const AudioPatch({
    this.volume,
    this.muted,
    this.outputChanged = false,
    this.outputLabel,
    this.bitPerfectStatus,
    this.isDirect,
    this.bitPerfectKind,
  });

  final double? volume;
  final bool? muted;

  /// The event carried a new output/stream selection; [outputLabel] may be null.
  final bool outputChanged;
  final String? outputLabel;

  /// The verdict text that belongs with [outputLabel] (never stored in its place).
  final String? bitPerfectStatus;
  final bool? isDirect;
  final BitPerfect? bitPerfectKind;
}

/// A `Notice` the engine raised (errors, scan results, …).
final class Notice {
  const Notice({required this.level, required this.text});

  final NoticeLevel level;
  final String text;
}

/// Severity of a [Notice].
enum NoticeLevel { info, success, warn, error }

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
    this.audio,
    this.libraryMeta,
    this.settingsChanged = false,
    this.collectionsChanged = false,
    this.statsChanged = false,
    this.notice,
    this.quitRequested = false,
    this.engineStopped = false,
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
  final AudioPatch? audio;
  final LibraryMeta? libraryMeta;
  final bool settingsChanged;
  final bool collectionsChanged;
  final bool statsChanged;
  final Notice? notice;

  /// `WindowCommand(Quit)`: the engine (or the tray / media session) asks the host to close.
  ///
  /// The engine may already be shutting down: send `Engine::Shutdown` if it has not been sent,
  /// then wait for [engineStopped] before ending the process.
  final bool quitRequested;

  /// `Engine::ShutdownComplete`: the coordinator flushed the session, listens and settings and
  /// every bridge call now fails with `EngineClosed`. The process may exit cleanly.
  final bool engineStopped;
}

/// One album row of the paged grid.
final class AlbumSummary {
  const AlbumSummary({
    required this.key,
    required this.name,
    required this.artist,
    required this.year,
    required this.trackCount,
    required this.durationS,
    this.coverThumbPath,
    this.quality,
  });

  /// Opaque: send it back unchanged; never rebuild it from the album name.
  final String key;
  final String name;
  final String artist;
  final int year;
  final int trackCount;
  final double durationS;

  /// A file path into the Rust cover cache; the UI loads it with `Image.file`.
  final String? coverThumbPath;

  /// The engine's quality label (`FLAC / 24BIT / 96KHZ`), shown verbatim on a
  /// card as a data label (UX_SPEC §10.1).
  final String? quality;
}

/// One page of the album grid.
final class AlbumPage {
  const AlbumPage({
    required this.items,
    required this.offset,
    required this.total,
    required this.generation,
  });

  final List<AlbumSummary> items;
  final int offset;

  /// Rows in the whole list before `offset`/`limit`.
  final int total;
  final int generation;
}

/// The colour-scheme preference stored in the settings.
enum ColorSchemePreference { system, dark, light }

/// The theme inputs read once at bootstrap.
final class ThemeSetup {
  const ThemeSetup({
    required this.seed,
    required this.accentFromCover,
    required this.colorScheme,
  });

  /// `0xRRGGBB`: the cover accent when usable, otherwise the default accent.
  final int seed;
  final bool accentFromCover;
  final ColorSchemePreference colorScheme;
}

/// How often the engine emits position ticks (plan §3.2, tick throttling).
enum TickMode { active, unfocused, paused }

/// The bridge surface the app depends on.
///
/// Every method is async and must not be called from a widget's `build` (§3.8 Dart rule 2): the
/// `application/` layer calls it and the projection store folds the results.
abstract interface class Bridge {
  /// Starts the engine, or returns the one already running.
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const [],
  });

  /// The colour preferences and the initial scheme seed, read before the first frame.
  ///
  /// Must not wait for the engine bootstrap (I4): the stored preferences come straight from the
  /// settings file. Changes after startup arrive as events and `settings()`.
  Future<ThemeSetup> themeSetup();

  /// The attach stream: one snapshot item first, then sequenced events already filtered to
  /// `seq > snapshot.seq`; a lagging subscriber gets a resync item carrying a fresh snapshot.
  Stream<ProjectionEvent> events();

  /// One page of the album grid, in the stored (added-descending) order.
  Future<AlbumPage> albumsPage({required int offset, required int limit});

  /// One page of an album's tracks, in the album's own (disc and track) order.
  Future<TrackPage> tracksPage({
    required String albumKey,
    required int offset,
    required int limit,
  });

  /// Plays one album by its opaque key, in stored order, optionally starting at `start`.
  Future<void> playAlbum(String albumKey, {int? start, bool shuffle = false});

  /// Starts a playback source from track keys; the engine resolves the keys.
  ///
  /// [kind], [title] and [key] build the engine's source descriptor. The list
  /// is a track-key list already in the app's hands (a page, a playlist, a
  /// selection): no whole-library list is ever built in Dart.
  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  });

  /// Inserts tracks at the front of "Play next" / appends them to the queue.
  Future<void> insertPlayNext(List<String> trackKeys);
  Future<void> addToQueue(List<String> trackKeys);

  /// Jumps to, removes or clears queue rows (O-15, WP5.4).
  Future<void> jumpToQueue({required QueueSection section, required int index});
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
  });
  Future<void> clearQueue(QueueClearScope scope);

  /// Play / pause, previous, next, shuffle, repeat.
  Future<void> togglePlayPause();
  Future<void> next();
  Future<void> previous();
  Future<void> toggleShuffle();
  Future<void> cycleRepeat();
  Future<void> toggleMute();

  /// Library scan controls (UX_SPEC §7.1 "App").
  Future<void> rescanLibrary();
  Future<void> cancelScan();

  /// Seeks to an absolute position in seconds, and sets the linear volume (`0.0..=1.0`).
  Future<void> seek(double seconds);
  Future<void> setVolume(double volume);

  /// How often the engine emits position ticks.
  Future<void> setTickMode(TickMode mode);

  /// Asks for a clean shutdown; `ShutdownComplete` arrives as the last event.
  Future<void> shutdown();
}
