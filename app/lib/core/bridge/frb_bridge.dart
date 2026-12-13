/// The `flutter_rust_bridge` implementation of [Bridge].
///
/// This is the **only** file outside generated code that imports `src/rust` (§3.8 Dart rule 1).
/// It maps the generated DTOs to the app models in `bridge.dart`, so no widget or notifier ever
/// sees a `BridgeError` code, a `SnapshotDto` or an frb enum.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust;
import 'package:azurose/src/rust/api/event.dart' as rust_event;
import 'package:azurose/src/rust/api/event/audio.dart' as rust_audio;
import 'package:azurose/src/rust/api/event/collections.dart'
    as rust_collections;
import 'package:azurose/src/rust/api/event/engine.dart' as rust_engine_event;
import 'package:azurose/src/rust/api/event/library.dart' as rust_library_event;
import 'package:azurose/src/rust/api/event/platform.dart' as rust_platform;
import 'package:azurose/src/rust/api/event/settings.dart'
    as rust_settings_event;
import 'package:azurose/src/rust/api/event/transport.dart' as rust_transport;
import 'package:azurose/src/rust/api/library.dart' as rust_library;
import 'package:azurose/src/rust/api/player.dart' as rust_player;
import 'package:azurose/src/rust/api/settings.dart' as rust_settings;
import 'package:azurose/src/rust/api/snapshot.dart' as rust_snapshot;
import 'package:azurose/src/rust/api/theme.dart' as rust_theme;
import 'package:azurose/src/rust/frb_generated.dart';

/// The production bridge: frb generated bindings behind the [Bridge] interface.
final class FrbBridge implements Bridge {
  bool _initialized = false;

  @override
  Future<BridgeInfo> init({
    String? appDir,
    bool silentBackend = false,
    List<String> openUris = const [],
  }) async {
    if (!_initialized) {
      await RustLib.init();
      _initialized = true;
    }
    final rust.BridgeInfo info = await rust.init(
      appDir: appDir,
      silentBackend: silentBackend,
      openUris: openUris,
    );
    return BridgeInfo(
      appDir: info.appDir,
      backend: switch (info.backend) {
        rust.BridgeBackend.mpv => BridgeBackend.mpv,
        rust.BridgeBackend.silent => BridgeBackend.silent,
      },
      reused: info.reused,
    );
  }

  @override
  Future<ThemeSetup> themeSetup() async {
    // I4: the stored preferences come straight from `native-settings.json`, so the first frame
    // does not wait for the coordinator (library load + audio setup). The app reads this once at
    // bootstrap. `Settings::Saved` and the current track's cover do not re-theme the running app
    // yet; TODO(P5): the appearance slice re-reads `color_preferences()` and `cover_seed(...)` on
    // `Settings::Saved` and `Transport::CurrentChanged`, then rebuilds the theme.
    final rust_theme.ColorPreferences prefs = await rust_theme
        .startupColorPreferences();
    // TODO(P5): the seed is the default accent until the app knows the loaded track's cover path,
    // and no event refreshes it yet. P5's appearance slice re-reads `cover_seed(Some(path))` on
    // `Transport::CurrentChanged` and rebuilds the theme.
    final rust_theme.CoverSeed seed = await rust_theme.coverSeed(
      accentFromCover: prefs.accentFromCover,
    );
    return ThemeSetup(
      seed: seed.seed,
      accentFromCover: prefs.accentFromCover,
      colorScheme: switch (prefs.colorScheme) {
        rust_settings.ColorSchemePref.system => ColorSchemePreference.system,
        rust_settings.ColorSchemePref.dark => ColorSchemePreference.dark,
        rust_settings.ColorSchemePref.light => ColorSchemePreference.light,
      },
    );
  }

  @override
  Stream<ProjectionEvent> events() => rust.events().map(_eventFromDto);

  @override
  Future<AlbumPage> albumsPage({
    required int offset,
    required int limit,
  }) async {
    final rust_library.AlbumPage page = await rust_library.albumsPage(
      sort: rust_library.LibrarySort.addedDesc,
      offset: offset,
      limit: limit,
    );
    return AlbumPage(
      items: page.items
          .map(
            (rust_library.AlbumSummary a) => AlbumSummary(
              key: a.key,
              name: a.name,
              artist: a.artist,
              year: a.year,
              trackCount: a.trackCount,
              durationS: a.durationS,
              coverThumbPath: a.coverThumb,
              quality: a.quality,
            ),
          )
          .toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<TrackPage> tracksPage({
    required String albumKey,
    required int offset,
    required int limit,
  }) async {
    final rust_library.TrackPage page = await rust_library.tracksPage(
      scope: rust_library.TrackScopeDto(
        kind: rust_library.TrackScopeKind.album,
        key: albumKey,
      ),
      // One album's rows share an `added_at`; the stable sort therefore keeps the engine's disc
      // and track order.
      sort: rust_library.LibrarySort.addedDesc,
      offset: offset,
      limit: limit,
    );
    return TrackPage(
      items: page.items
          .map(
            (rust_library.TrackSummary t) => TrackRow(
              key: t.key,
              title: t.title,
              artist: t.artist,
              album: t.album,
              durationS: t.durationS,
              trackNumber: t.trackNumber,
              discNumber: t.discNumber,
            ),
          )
          .toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<void> playAlbum(String albumKey, {int? start, bool shuffle = false}) =>
      rust_player.playAlbum(
        albumKey: albumKey,
        start: start,
        shuffle: shuffle ? true : null,
      );

  @override
  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  }) => rust_player.playSource(
    source: rust.SourceDescriptor(
      kind: switch (kind) {
        PlaySourceKind.album => rust.SourceKind.album,
        PlaySourceKind.artist => rust.SourceKind.artist,
        PlaySourceKind.playlist => rust.SourceKind.playlist,
        PlaySourceKind.liked => rust.SourceKind.liked,
        PlaySourceKind.smartPlaylist => rust.SourceKind.smartPlaylist,
        PlaySourceKind.search => rust.SourceKind.search,
        PlaySourceKind.library => rust.SourceKind.library_,
      },
      title: title,
      key: key,
    ),
    trackKeys: trackKeys,
    start: start,
    shuffle: shuffle ? true : null,
  );

  @override
  Future<void> insertPlayNext(List<String> trackKeys) =>
      rust_player.insertPlayNext(trackKeys: trackKeys);

  @override
  Future<void> addToQueue(List<String> trackKeys) =>
      rust_player.addToQueue(trackKeys: trackKeys);

  @override
  Future<void> jumpToQueue({
    required QueueSection section,
    required int index,
  }) => rust_player.jumpToQueue(section: _queueSection(section), index: index);

  @override
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
  }) => rust_player.removeFromQueue(
    section: _queueSection(section),
    index: index,
  );

  @override
  Future<void> clearQueue(QueueClearScope scope) => rust_player.clearQueue(
    scope: switch (scope) {
      QueueClearScope.all => rust.QueueScope.all,
      QueueClearScope.playNext => rust.QueueScope.playNext,
      QueueClearScope.source => rust.QueueScope.source,
    },
  );

  @override
  Future<void> togglePlayPause() =>
      rust_player.send(command: rust_player.EngineCommand.togglePlayPause);

  @override
  Future<void> next() =>
      rust_player.send(command: rust_player.EngineCommand.next);

  @override
  Future<void> previous() =>
      rust_player.send(command: rust_player.EngineCommand.previous);

  @override
  Future<void> toggleShuffle() =>
      rust_player.send(command: rust_player.EngineCommand.toggleShuffle);

  @override
  Future<void> cycleRepeat() =>
      rust_player.send(command: rust_player.EngineCommand.cycleRepeat);

  @override
  Future<void> toggleMute() =>
      rust_player.send(command: rust_player.EngineCommand.toggleMute);

  @override
  Future<void> rescanLibrary() =>
      rust_player.send(command: rust_player.EngineCommand.rescanLibrary);

  @override
  Future<void> cancelScan() =>
      rust_player.send(command: rust_player.EngineCommand.cancelScan);

  @override
  Future<void> seek(double seconds) => rust_player.seek(seconds: seconds);

  @override
  Future<void> setVolume(double volume) =>
      rust_player.setVolume(volume: volume);

  @override
  Future<void> setTickMode(TickMode mode) => rust_player.setTickMode(
    mode: switch (mode) {
      TickMode.active => rust.PlaybackTickMode.active,
      TickMode.unfocused => rust.PlaybackTickMode.unfocused,
      TickMode.paused => rust.PlaybackTickMode.paused,
    },
  );

  @override
  Future<void> shutdown() => rust.shutdown();
}

rust_player.QueueSectionDto _queueSection(QueueSection section) =>
    switch (section) {
      QueueSection.playNext => rust_player.QueueSectionDto.playNext,
      QueueSection.source => rust_player.QueueSectionDto.source,
    };

// ---------------------------------------------------------------------------------------------
// DTO -> app model mapping
// ---------------------------------------------------------------------------------------------

AppSnapshot _snapshotFromDto(rust_snapshot.SnapshotDto dto) => AppSnapshot(
  seq: dto.seq,
  playback: _playbackFromDto(dto.playback),
  queue: _queueFromDto(dto.queue),
  audio: _audioFromDto(dto.audio),
  libraryMeta: _libraryMetaFromDto(dto.libraryMeta),
  settingsGeneration: dto.settingsGeneration,
  collectionsGeneration: dto.collectionsGeneration,
  statsGeneration: dto.statsGeneration,
);

PlaybackState _playbackFromDto(rust_snapshot.PlaybackStateDto dto) =>
    PlaybackState(
      current: dto.current == null ? null : _trackFromDto(dto.current!),
      playing: dto.playing,
      positionS: dto.positionS,
      durationS: dto.durationS,
      buffering: dto.buffering,
    );

QueueState _queueFromDto(rust_snapshot.QueueStateDto dto) => QueueState(
  revision: dto.revision,
  playNextLen: dto.playNextLen,
  sourceLen: dto.source.len,
  playNextPos: dto.playNextPos,
  shuffle: dto.shuffle,
  repeat: switch (dto.repeat) {
    rust.RepeatMode.off => RepeatMode.off,
    rust.RepeatMode.all => RepeatMode.all,
    rust.RepeatMode.one => RepeatMode.one,
  },
  canNext: dto.canNext,
  canPrevious: dto.canPrevious,
);

AudioState _audioFromDto(rust_snapshot.AudioStateDto dto) => AudioState(
  volume: dto.volume,
  muted: dto.muted,
  outputLabel: dto.outputLabel,
  isDirect: dto.isDirect,
  bitPerfectKind: _bitPerfect(dto.bitPerfectKind),
);

LibraryMeta _libraryMetaFromDto(rust_snapshot.LibraryMetaDto dto) =>
    LibraryMeta(
      generation: dto.generation,
      albumCount: dto.albumCount,
      trackCount: dto.trackCount,
      restoredFromBackup: dto.restoredFromBackup,
    );

LibraryMeta _libraryMetaFromChanged(rust_library_event.LibraryChangedDto dto) =>
    LibraryMeta(
      generation: dto.generation,
      albumCount: dto.albumCount,
      trackCount: dto.trackCount,
      restoredFromBackup: dto.restoredFromBackup,
    );

Track _trackFromDto(rust.TrackRef dto) => Track(
  key: dto.key,
  title: dto.title,
  artist: dto.artist,
  album: dto.album,
  durationS: dto.durationS,
);

BitPerfect _bitPerfect(rust.BitPerfectKind kind) => switch (kind) {
  rust.BitPerfectKind.unknown => BitPerfect.unknown,
  rust.BitPerfectKind.perfect => BitPerfect.perfect,
  rust.BitPerfectKind.direct => BitPerfect.direct,
  rust.BitPerfectKind.notPerfect => BitPerfect.notPerfect,
  rust.BitPerfectKind.inactive => BitPerfect.inactive,
};

ProjectionEvent _eventFromDto(rust_event.BridgeEvent dto) {
  final ProjectionEventKind kind = switch (dto.kind) {
    rust_event.BridgeEventKind.event => ProjectionEventKind.event,
    rust_event.BridgeEventKind.snapshot => ProjectionEventKind.snapshot,
    rust_event.BridgeEventKind.resync => ProjectionEventKind.resync,
    rust_event.BridgeEventKind.engineStopped =>
      ProjectionEventKind.engineStopped,
  };
  // Snapshot and resync items carry the full state and no domain payload: read the kind first.
  if (kind != ProjectionEventKind.event) {
    final rust_snapshot.SnapshotDto? snapshot = dto.snapshot;
    return ProjectionEvent(
      kind: kind,
      seq: dto.seq,
      snapshot: snapshot == null ? null : _snapshotFromDto(snapshot),
      resyncSkipped: dto.resyncSkipped,
      engineStopped: kind == ProjectionEventKind.engineStopped,
    );
  }

  final rust_transport.TransportEvent? transport = dto.transport;
  final rust_audio.AudioEvent? audio = dto.audio;
  final rust_library_event.LibraryEvent? libraryEvents = dto.libraryEvents;
  final rust_collections.CollectionsEvent? collections = dto.collections;
  final rust_settings_event.SettingsEvent? settings = dto.settings;
  final rust_engine_event.EngineEventDto? engine = dto.engine;
  final rust_platform.PlatformEvent? platform = dto.platform;

  return ProjectionEvent(
    seq: dto.seq,
    currentChanged:
        transport?.kind == rust_transport.TransportEventKind.currentChanged,
    current: transport?.current == null
        ? null
        : _trackFromDto(transport!.current!),
    playing: transport?.playback?.playing,
    durationS: transport?.playback?.durationS,
    buffering:
        transport?.buffering ??
        (transport?.kind == rust_transport.TransportEventKind.playbackState
            ? transport?.playback?.buffering
            : null),
    positionS: transport?.position?.positionS,
    queue: transport?.queue == null ? null : _queueFromEvent(transport!.queue!),
    audio: audio == null ? null : _audioPatchFromEvent(audio),
    libraryMeta: libraryEvents?.changed == null
        ? null
        : _libraryMetaFromChanged(libraryEvents!.changed!),
    settingsChanged:
        settings?.kind == rust_settings_event.SettingsEventKind.saved,
    collectionsChanged:
        collections?.kind == rust_collections.CollectionsEventKind.updated ||
        collections?.kind == rust_collections.CollectionsEventKind.likedChanged,
    statsChanged:
        collections?.kind == rust_collections.CollectionsEventKind.statsUpdated,
    // B1: the engine's signal handlers emit `WindowCommand(Quit)` and then
    // `ShutdownComplete`. Both must reach the app: the first drives the shutdown, the second is
    // the point where session/listen/settings files are written and the process may exit.
    quitRequested:
        platform?.kind == rust_platform.PlatformEventKind.windowCommand &&
        platform?.window == rust_platform.WindowAction.quit,
    engineStopped:
        engine?.kind == rust_engine_event.EngineEventKind.shutdownComplete,
    notice: engine?.notice == null
        ? null
        : Notice(
            level: _noticeLevel(engine!.notice!.kind),
            text: engine.notice!.text,
          ),
  );
}

QueueState _queueFromEvent(rust_transport.QueueChangedDto dto) => QueueState(
  revision: dto.revision,
  playNextLen: dto.playNextLen,
  sourceLen: dto.sourceLen,
  playNextPos: dto.playNextPos,
  shuffle: dto.shuffle,
  repeat: switch (dto.repeat) {
    rust.RepeatMode.off => RepeatMode.off,
    rust.RepeatMode.all => RepeatMode.all,
    rust.RepeatMode.one => RepeatMode.one,
  },
  canNext: dto.canNext,
  canPrevious: dto.canPrevious,
);

AudioPatch? _audioPatchFromEvent(rust_audio.AudioEvent event) {
  switch (event.kind) {
    case rust_audio.AudioEventKind.volumeChanged:
      final rust_audio.VolumeDto? volume = event.volume;
      if (volume == null) {
        return null;
      }
      return AudioPatch(volume: volume.volume, muted: volume.muted);
    case rust_audio.AudioEventKind.directStatus:
      final rust_audio.DirectStatus? status = event.directStatus;
      if (status == null) {
        return null;
      }
      return AudioPatch(
        outputChanged: true,
        // The device keeps its own name; the verdict is a separate field (never a label swap).
        outputLabel: status.audioDevice,
        bitPerfectStatus: status.bitPerfectStatus,
        isDirect: status.directActive,
        bitPerfectKind: _bitPerfect(status.bitPerfectKind),
      );
    case rust_audio.AudioEventKind.devicesUpdated:
    case rust_audio.AudioEventKind.streamInfo:
    case rust_audio.AudioEventKind.replayGainStatus:
      // P4's player bar does not draw them; P5 adds the output panel.
      return null;
  }
}

NoticeLevel _noticeLevel(rust_engine_event.NoticeKind kind) => switch (kind) {
  rust_engine_event.NoticeKind.info => NoticeLevel.info,
  rust_engine_event.NoticeKind.success => NoticeLevel.success,
  rust_engine_event.NoticeKind.warn => NoticeLevel.warn,
  rust_engine_event.NoticeKind.error => NoticeLevel.error,
};
