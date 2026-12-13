/// The app-side face of the Rust bridge.
///
/// This file is the only place outside `core/bridge/frb_bridge.dart` that knows what the
/// projection store (O-05) and the widgets consume; it holds plain immutable models and an
/// interface, never a generated `src/rust` type (§3.8 Dart rule 1). The frb implementation maps
/// DTOs here, and tests implement the same interface with a fake.
library;

import 'package:azurose/core/bridge/bridge_platform.dart';

// The platform types and the projection-event item live in sibling files
// (file-size rule, §3.8 Dart rule 3); they are part of this library's public
// surface, re-exported so `bridge.dart` consumers see one vocabulary.
export 'package:azurose/core/bridge/bridge_events.dart';
export 'package:azurose/core/bridge/bridge_platform.dart';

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
enum QueueClearScope { all, playNext, source, upcoming }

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
    this.platform = const PlatformState.empty(),
  });

  final int seq;
  final PlaybackState playback;
  final QueueState queue;
  final AudioState audio;
  final LibraryMeta libraryMeta;
  final int settingsGeneration;
  final int collectionsGeneration;
  final int statsGeneration;

  /// The last platform/audio values (devices, Direct status, accent, …).
  final PlatformState platform;

  AppSnapshot copyWith({
    int? seq,
    PlaybackState? playback,
    QueueState? queue,
    AudioState? audio,
    LibraryMeta? libraryMeta,
    int? settingsGeneration,
    int? collectionsGeneration,
    int? statsGeneration,
    PlatformState? platform,
  }) => AppSnapshot(
    seq: seq ?? this.seq,
    playback: playback ?? this.playback,
    queue: queue ?? this.queue,
    audio: audio ?? this.audio,
    libraryMeta: libraryMeta ?? this.libraryMeta,
    settingsGeneration: settingsGeneration ?? this.settingsGeneration,
    collectionsGeneration: collectionsGeneration ?? this.collectionsGeneration,
    statsGeneration: statsGeneration ?? this.statsGeneration,
    platform: platform ?? this.platform,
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

/// What an undo slot restores (the engine's `UndoKind`).
enum UndoKind { removeFromQueue, clearQueue, moveInQueue, deletePlaylist }

/// The live undo slot announced by `Engine::UndoAvailable`.
final class UndoAvailable {
  const UndoAvailable({
    required this.kind,
    required this.token,
    required this.expiresAtMs,
  });

  final UndoKind kind;
  final int token;
  final int expiresAtMs;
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

/// The theme inputs read once at bootstrap, and the live theme's start state.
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

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ThemeSetup &&
          seed == other.seed &&
          accentFromCover == other.accentFromCover &&
          colorScheme == other.colorScheme;

  @override
  int get hashCode => Object.hash(seed, accentFromCover, colorScheme);
}

/// The live colour preferences, re-read when settings are saved.
final class ColorPreferences {
  const ColorPreferences({
    required this.accentFromCover,
    required this.colorScheme,
  });

  final bool accentFromCover;
  final ColorSchemePreference colorScheme;
}

/// The shell's slice of the settings: the two switches the shell itself reads.
///
/// The full settings model belongs to the settings feature (WP5.5); the shell
/// only needs whether the desktop title bar's window buttons show and whether
/// the large rail starts extended (`SidebarVisible`, UX-D2).
final class ShellSettings {
  const ShellSettings({
    required this.showTitlebar,
    required this.sidebarVisible,
  });

  /// `ShowTitlebar`: when off, only the title bar's window buttons hide; the
  /// drag region and the search field stay (UX_SPEC §4.1, coordinator
  /// confirmation in the WP5.1 review).
  final bool showTitlebar;

  /// `SidebarVisible`: the Large rail's extended state (UX-D2).
  final bool sidebarVisible;
}

/// How often the engine emits position ticks (plan §3.2, tick throttling).
enum TickMode { active, unfocused, paused }
