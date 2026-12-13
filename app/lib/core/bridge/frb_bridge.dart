/// The `flutter_rust_bridge` implementation of [Bridge].
///
/// This is the **only** file outside generated code that imports `src/rust` (§3.8 Dart rule 1).
/// It maps the generated DTOs to the app models in `bridge.dart`, so no widget or notifier ever
/// sees a `BridgeError` code, a `SnapshotDto` or an frb enum.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust;
import 'package:azurose/src/rust/api/event.dart' as rust_event;
import 'package:azurose/src/rust/api/library.dart' as rust_library;
import 'package:azurose/src/rust/api/settings.dart' as rust_settings;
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
    final rust_theme.ColorPreferences prefs = await rust_theme
        .colorPreferences();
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
  Future<AppSnapshot> snapshot() async =>
      _snapshotFromDto(await rust.snapshot());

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
            ),
          )
          .toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<void> playAlbum(String albumKey) => rust.playAlbum(albumKey: albumKey);

  @override
  Future<void> togglePlayPause() =>
      rust.send(command: rust.EngineCommand.togglePlayPause);

  @override
  Future<void> next() => rust.send(command: rust.EngineCommand.next);

  @override
  Future<void> previous() => rust.send(command: rust.EngineCommand.previous);

  @override
  Future<void> seek(double seconds) => rust.seek(seconds: seconds);

  @override
  Future<void> setVolume(double volume) => rust.setVolume(volume: volume);

  @override
  Future<void> setTickMode(TickMode mode) => rust.setTickMode(
    mode: switch (mode) {
      TickMode.active => rust.PlaybackTickMode.active,
      TickMode.unfocused => rust.PlaybackTickMode.unfocused,
      TickMode.paused => rust.PlaybackTickMode.paused,
    },
  );

  @override
  Future<void> shutdown() => rust.shutdown();
}

// ---------------------------------------------------------------------------------------------
// DTO -> app model mapping
// ---------------------------------------------------------------------------------------------

AppSnapshot _snapshotFromDto(rust.SnapshotDto dto) => AppSnapshot(
  seq: dto.seq,
  playback: _playbackFromDto(dto.playback),
  queue: _queueFromDto(dto.queue),
  audio: _audioFromDto(dto.audio),
  libraryMeta: _libraryMetaFromDto(dto.libraryMeta),
  settingsGeneration: dto.settingsGeneration,
  collectionsGeneration: dto.collectionsGeneration,
  statsGeneration: dto.statsGeneration,
);

PlaybackState _playbackFromDto(rust.PlaybackStateDto dto) => PlaybackState(
  current: dto.current == null ? null : _trackFromDto(dto.current!),
  playing: dto.playing,
  positionS: dto.positionS,
  durationS: dto.durationS,
  buffering: dto.buffering,
);

QueueState _queueFromDto(rust.QueueStateDto dto) => QueueState(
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

AudioState _audioFromDto(rust.AudioStateDto dto) => AudioState(
  volume: dto.volume,
  muted: dto.muted,
  outputLabel: dto.outputLabel,
  isDirect: dto.isDirect,
  bitPerfectKind: _bitPerfect(dto.bitPerfectKind),
);

LibraryMeta _libraryMetaFromDto(rust.LibraryMetaDto dto) => LibraryMeta(
  generation: dto.generation,
  albumCount: dto.albumCount,
  trackCount: dto.trackCount,
  restoredFromBackup: dto.restoredFromBackup,
);

LibraryMeta _libraryMetaFromChanged(rust_event.LibraryChangedDto dto) =>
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
  final rust_event.TransportEvent? transport = dto.transport;
  final rust_event.AudioEvent? audio = dto.audio;
  final rust_event.LibraryEvent? libraryEvents = dto.libraryEvents;
  final rust_event.CollectionsEvent? collections = dto.collections;
  final rust_event.SettingsEvent? settings = dto.settings;
  final rust_event.EngineEventDto? engine = dto.engine;

  return ProjectionEvent(
    seq: dto.seq,
    resyncRequired: dto.resyncSkipped != null,
    currentChanged:
        transport?.kind == rust_event.TransportEventKind.currentChanged,
    current: transport?.current == null
        ? null
        : _trackFromDto(transport!.current!),
    playing: transport?.playback?.playing,
    durationS: transport?.playback?.durationS,
    buffering:
        transport?.buffering ??
        (transport?.kind == rust_event.TransportEventKind.playbackState
            ? transport?.playback?.buffering
            : null),
    positionS: transport?.position?.positionS,
    queue: transport?.queue == null ? null : _queueFromEvent(transport!.queue!),
    audio: audio == null ? null : _audioPatchFromEvent(audio),
    libraryMeta: libraryEvents?.changed == null
        ? null
        : _libraryMetaFromChanged(libraryEvents!.changed!),
    settingsChanged: settings?.kind == rust_event.SettingsEventKind.saved,
    collectionsChanged:
        collections?.kind == rust_event.CollectionsEventKind.updated ||
        collections?.kind == rust_event.CollectionsEventKind.likedChanged,
    statsChanged:
        collections?.kind == rust_event.CollectionsEventKind.statsUpdated,
    notice: engine?.notice == null
        ? null
        : Notice(
            level: _noticeLevel(engine!.notice!.kind),
            text: engine.notice!.text,
          ),
  );
}

QueueState _queueFromEvent(rust_event.QueueChangedDto dto) => QueueState(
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

AudioPatch? _audioPatchFromEvent(rust_event.AudioEvent event) {
  switch (event.kind) {
    case rust_event.AudioEventKind.volumeChanged:
      final rust_event.VolumeDto? volume = event.volume;
      if (volume == null) {
        return null;
      }
      return AudioPatch(volume: volume.volume, muted: volume.muted);
    case rust_event.AudioEventKind.directStatus:
      final rust_event.DirectStatus? status = event.directStatus;
      if (status == null) {
        return null;
      }
      return AudioPatch(
        outputChanged: true,
        outputLabel: status.bitPerfectStatus.isEmpty
            ? status.audioDevice
            : status.bitPerfectStatus,
        isDirect: status.directActive,
        bitPerfectKind: _bitPerfect(status.bitPerfectKind),
      );
    case rust_event.AudioEventKind.devicesUpdated:
    case rust_event.AudioEventKind.streamInfo:
    case rust_event.AudioEventKind.replayGainStatus:
      // P4's player bar does not draw them; P5 adds the output panel.
      return null;
  }
}

NoticeLevel _noticeLevel(rust_event.NoticeKind kind) => switch (kind) {
  rust_event.NoticeKind.info => NoticeLevel.info,
  rust_event.NoticeKind.success => NoticeLevel.success,
  rust_event.NoticeKind.warn => NoticeLevel.warn,
  rust_event.NoticeKind.error => NoticeLevel.error,
};
