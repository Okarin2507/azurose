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

/// Repeat mode of the playback source.
enum RepeatMode { off, all, one }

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
    required this.isDirect,
    required this.bitPerfectKind,
  });

  final double volume;
  final bool muted;
  final String? outputLabel;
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

/// The attach state: everything a fresh UI needs, with `seq` (plan §3.2, step 2).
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
    this.isDirect,
    this.bitPerfectKind,
  });

  final double? volume;
  final bool? muted;

  /// The event carried a new output/stream selection; [outputLabel] may be null.
  final bool outputChanged;
  final String? outputLabel;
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

/// One flattened engine event, folded into the snapshot by the projection store.
///
/// Every field is optional: an event carries only the domain it belongs to. `seq` is the
/// engine's sequence number, and `resyncRequired` is set when the bridge's event buffer dropped
/// events and the store must take a fresh snapshot.
final class ProjectionEvent {
  const ProjectionEvent({
    required this.seq,
    this.resyncRequired = false,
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
  });

  final int seq;
  final bool resyncRequired;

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

  /// The colour preferences and the initial scheme seed.
  Future<ThemeSetup> themeSetup();

  /// Attaches: the events stream is subscribed first, then this snapshot is applied.
  Future<AppSnapshot> snapshot();

  /// Every engine event, flattened and sequenced. Subscribe before [snapshot].
  Stream<ProjectionEvent> events();

  /// One page of the album grid, in the stored (added-descending) order.
  Future<AlbumPage> albumsPage({required int offset, required int limit});

  /// Plays one album by its opaque key, in stored order.
  Future<void> playAlbum(String albumKey);

  /// Play / pause, previous, next.
  Future<void> togglePlayPause();
  Future<void> next();
  Future<void> previous();

  /// Seeks to an absolute position in seconds, and sets the linear volume (`0.0..=1.0`).
  Future<void> seek(double seconds);
  Future<void> setVolume(double volume);

  /// How often the engine emits position ticks.
  Future<void> setTickMode(TickMode mode);

  /// Asks for a clean shutdown; `ShutdownComplete` arrives as the last event.
  Future<void> shutdown();
}
