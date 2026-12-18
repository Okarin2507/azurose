/// Plain app-side state models shared by the bridge interface and the projection store.
///
/// No generated `src/rust` type appears here (§3.8 Dart rule 1); `frb_bridge.dart` maps the DTOs.
library;

import 'package:azurose/core/bridge/bridge_platform.dart';
import 'package:azurose/core/bridge/bridge_ytm_models.dart';
import 'package:azurose/core/bridge/track_model.dart';

// The platform types and the projection-event item live in sibling files
// (file-size rule, §3.8 Dart rule 3); they are part of this library's public
// surface, re-exported so `bridge.dart` consumers see one vocabulary.
export 'package:azurose/core/bridge/bridge_platform.dart';
export 'package:azurose/core/bridge/bridge_ytm_models.dart';
export 'package:azurose/core/bridge/track_model.dart';

/// The audio backend the bridge built at `init`.
enum BridgeBackend {
  /// The real desktop backend (`libmpv`, Direct ALSA, the PipeWire bridge).
  mpv,

  /// The silent backend: no audio, deterministic, used by tests.
  silent,

  /// A platform-registered foreign backend (Android ExoPlayer / USB DAC, iOS).
  foreign,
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

/// What [Bridge.clearQueue] clears (GAP-E3).
enum QueueClearScope { all, playNext, source, upcoming }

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

/// One row address in the two-section queue (WP5.4, O-15): its section plus
/// the index inside that section.
final class QueueRef {
  const QueueRef({required this.section, required this.index});

  final QueueSection section;
  final int index;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is QueueRef && section == other.section && index == other.index;

  @override
  int get hashCode => Object.hash(section, index);

  @override
  String toString() => 'QueueRef(${section.name}, $index)';
}

/// One queue row as the paged queue query returns it.
final class QueueItem {
  const QueueItem({required this.ref, required this.track});

  /// Where the row sits in its section.
  final QueueRef ref;

  /// The track at that row.
  final Track track;
}

/// One page of a queue section (`Bridge.queuePage`).
final class QueuePage {
  const QueuePage({
    required this.items,
    required this.offset,
    required this.total,
    required this.generation,
  });

  final List<QueueItem> items;
  final int offset;

  /// Rows in the whole section, before `offset`/`limit`.
  final int total;

  /// Queue revision this page was computed from.
  final int generation;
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
    this.sourceTitle,
    this.sourceCursor,
    this.upcomingSourceStart = 0,
    this.sourceKnown = false,
    this.currentRef,
  });

  final int revision;
  final int playNextLen;
  final int sourceLen;
  final int playNextPos;
  final bool shuffle;
  final RepeatMode repeat;
  final bool canNext;
  final bool canPrevious;

  /// The playback source's display title ("Next from …", O-15), from the
  /// snapshot's or a `QueueChanged` event's source summary (WP5.4 review);
  /// the projection store preserves it across events that omit a summary.
  final String? sourceTitle;

  /// Whether [sourceTitle]/[sourceCursor] came from a source summary on
  /// this state (snapshot always; events when they carry one). When true a
  /// null title is authoritative — an untitled source replaces the old
  /// one instead of inheriting its title (WP5.4 review round 2).
  final bool sourceKnown;

  /// The source cursor: the current row's index inside the source section
  /// while a source track plays (the snapshot's value; derived from
  /// [currentRef] on queue-change events for source rows).
  final int? sourceCursor;

  /// First upcoming source index (the engine's boundary/cursor rule, WP5.4
  /// review): where the source listing starts. Authoritative from both the
  /// snapshot and `QueueChanged` events.
  final int upcomingSourceStart;

  /// Where the current track sits in the queue, or null when nothing plays.
  final QueueRef? currentRef;

  QueueState copyWith({
    String? sourceTitle,
    bool clearSourceTitle = false,
    int? sourceCursor,
    int? upcomingSourceStart,
    bool? sourceKnown,
    QueueRef? currentRef,
    bool clearCurrentRef = false,
  }) => QueueState(
    revision: revision,
    playNextLen: playNextLen,
    sourceLen: sourceLen,
    playNextPos: playNextPos,
    shuffle: shuffle,
    repeat: repeat,
    canNext: canNext,
    canPrevious: canPrevious,
    sourceTitle: clearSourceTitle ? null : (sourceTitle ?? this.sourceTitle),
    sourceCursor: sourceCursor ?? this.sourceCursor,
    upcomingSourceStart: upcomingSourceStart ?? this.upcomingSourceStart,
    sourceKnown: sourceKnown ?? this.sourceKnown,
    currentRef: clearCurrentRef ? null : (currentRef ?? this.currentRef),
  );
}

/// One coded reason the signal is not bit-perfect (GAP-E8).
///
/// The chip localizes these; [AudioState.bitPerfectStatus] stays the fallback text.
enum BitPerfectReason {
  volume,
  equalizer,
  replayGain,
  resampling,
  channelMixing,
  bitDepthReduction,
  lossyCodec,
  sharedOutput,
  hardwareUnavailable,
  other,
}

/// What a backup / single-playlist ZIP holds (GAP-B5), read before importing it (§6.2).
final class ZipArchiveSummary {
  const ZipArchiveSummary({
    required this.playlists,
    required this.liked,
    required this.smart,
    required this.statsTracks,
    required this.listenFiles,
    required this.hasCollections,
    required this.hasStats,
    required this.hasSettings,
    required this.isSinglePlaylistExport,
  });

  final int playlists;
  final int liked;
  final int smart;
  final int statsTracks;
  final int listenFiles;
  final bool hasCollections;
  final bool hasStats;
  final bool hasSettings;

  /// True only for a one-playlist ZIP with no stats/settings/history: the import dialog
  /// offers no Merge/Replace choice for it (UX-D14).
  final bool isSinglePlaylistExport;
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
    this.bitPerfectReasons = const <BitPerfectReason>[],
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

  /// Coded not-bit-perfect reasons (GAP-E8); empty when perfect or unknown.
  final List<BitPerfectReason> bitPerfectReasons;
}

/// Library counts and generation.
final class LibraryMeta {
  const LibraryMeta({
    required this.generation,
    required this.albumCount,
    required this.trackCount,
    required this.restoredFromBackup,
    this.folderCount = 0,
  });

  final int generation;
  final int albumCount;
  final int trackCount;

  /// Configured library folders; zero means no library source exists yet.
  ///
  /// Defaults to zero so older test fixtures keep compiling; the engine always
  /// sends the real count. First-run detection (WP5.13) reads this together
  /// with [trackCount], never a marker file in the data directory.
  final int folderCount;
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
    this.ytmCompiled = false,
    this.ytmAuth = YtmAuthState.signedOut,
    this.ytmResolving,
    this.ytmVideo = YtmVideoInfo.none,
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

  /// Whether the engine was compiled with YouTube Music support.
  final bool ytmCompiled;

  /// The YouTube Music sign-in state.
  final YtmAuthState ytmAuth;

  /// The track key (`ytm:<videoId>`) currently resolving a stream, if any.
  final String? ytmResolving;

  /// The current YouTube Music track's music-video state.
  final YtmVideoInfo ytmVideo;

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
    bool? ytmCompiled,
    YtmAuthState? ytmAuth,
    String? ytmResolving,
    bool clearYtmResolving = false,
    YtmVideoInfo? ytmVideo,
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
    ytmCompiled: ytmCompiled ?? this.ytmCompiled,
    ytmAuth: ytmAuth ?? this.ytmAuth,
    ytmResolving: clearYtmResolving
        ? null
        : (ytmResolving ?? this.ytmResolving),
    ytmVideo: ytmVideo ?? this.ytmVideo,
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
    this.bitPerfectReasons,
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

  /// Coded not-bit-perfect reasons (GAP-E8) carried by this patch, when it has any.
  final List<BitPerfectReason>? bitPerfectReasons;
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
