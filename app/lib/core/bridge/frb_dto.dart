part of 'frb_bridge.dart';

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
  platform: PlatformState(
    devices: dto.devices
        .map((rust_audio.DeviceOption d) => _deviceFromDto(d))
        .toList(growable: false),
    directStatus: _directStatusFromDto(dto.directStatus),
    streamInfo: dto.streamInfo == null
        ? null
        : _streamInfoFromDto(dto.streamInfo!),
    systemDark: dto.systemDark,
    trayAvailable: dto.trayAvailable,
    accent: dto.accent == null ? null : _accentFromDto(dto.accent!),
    power: dto.power == null ? null : _powerTierFromDto(dto.power!),
  ),
  ytmCompiled: dto.ytmCompiled,
  ytmAuth: _ytmAuthFromSnapshotDto(dto.ytmAuth),
  ytmResolving: dto.ytmResolving,
  ytmVideo: _ytmVideoFromDto(dto.ytmVideo),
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
  sourceTitle: dto.source.descriptor.title,
  sourceKnown: true,
  sourceCursor: dto.source.cursor,
  upcomingSourceStart: dto.upcomingSourceStart,
  currentRef: dto.current == null ? null : _queueRefFromDto(dto.current!),
);

QueueRef _queueRefFromDto(rust_player.QueueRefDto ref) => QueueRef(
  section: switch (ref.section) {
    rust_player.QueueSectionDto.playNext => QueueSection.playNext,
    rust_player.QueueSectionDto.source => QueueSection.source,
  },
  index: ref.index,
);

AudioState _audioFromDto(rust_snapshot.AudioStateDto dto) => AudioState(
  volume: dto.volume,
  muted: dto.muted,
  outputLabel: dto.outputLabel,
  isDirect: dto.isDirect,
  bitPerfectKind: _bitPerfect(dto.bitPerfectKind),
  bitPerfectReasons: dto.bitPerfectReasons.map(_bitPerfectReason).toList(),
);

BitPerfectReason _bitPerfectReason(rust.BitPerfectReason reason) =>
    switch (reason) {
      rust.BitPerfectReason.volume => BitPerfectReason.volume,
      rust.BitPerfectReason.equalizer => BitPerfectReason.equalizer,
      rust.BitPerfectReason.replayGain => BitPerfectReason.replayGain,
      rust.BitPerfectReason.resampling => BitPerfectReason.resampling,
      rust.BitPerfectReason.channelMixing => BitPerfectReason.channelMixing,
      rust.BitPerfectReason.bitDepthReduction =>
        BitPerfectReason.bitDepthReduction,
      rust.BitPerfectReason.lossyCodec => BitPerfectReason.lossyCodec,
      rust.BitPerfectReason.sharedOutput => BitPerfectReason.sharedOutput,
      rust.BitPerfectReason.hardwareUnavailable =>
        BitPerfectReason.hardwareUnavailable,
      rust.BitPerfectReason.other => BitPerfectReason.other,
    };

LibraryMeta _libraryMetaFromDto(rust_snapshot.LibraryMetaDto dto) =>
    LibraryMeta(
      generation: dto.generation,
      albumCount: dto.albumCount,
      trackCount: dto.trackCount,
      restoredFromBackup: dto.restoredFromBackup,
      folderCount: dto.libraryFolderCount,
    );

LibraryMeta _libraryMetaFromChanged(rust_library_event.LibraryChangedDto dto) =>
    LibraryMeta(
      generation: dto.generation,
      albumCount: dto.albumCount,
      trackCount: dto.trackCount,
      restoredFromBackup: dto.restoredFromBackup,
      folderCount: dto.libraryFolderCount,
    );

Track _trackFromDto(rust.TrackRef dto) => Track(
  key: dto.key,
  title: dto.title,
  artist: dto.artist,
  album: dto.album,
  durationS: dto.durationS,
  codec: dto.codec,
  sampleRate: dto.sampleRate,
  bitsPerSample: dto.bitsPerSample,
  bitrateKbps: dto.bitrateKbps,
  albumKey: dto.albumKey,
  artistKey: dto.artistKey,
  isLocal: dto.isLocal,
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
  final rust_history_event.HistoryEvent? history = dto.history;
  final rust_tags.TagsEvent? tagsEvent = dto.tags;
  final rust_lyrics_event.LyricsEvent? lyricsEvent = dto.lyrics;
  final rust_audio.AudioEvent? audio = dto.audio;
  final rust_library_event.LibraryEvent? libraryEvents = dto.libraryEvents;
  final rust_collections.CollectionsEvent? collections = dto.collections;
  final rust_settings_event.SettingsEvent? settings = dto.settings;
  final rust_engine_event.EngineEventDto? engine = dto.engine;
  final rust_platform.PlatformEvent? platform = dto.platform;
  final rust_ytm_event.YtmEvent? ytmEvent = dto.ytm;
  final rust_library_event.ArtistPictureChangedDto? artistPicture =
      libraryEvents?.artistPicture;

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
    lyricsChanged:
        lyricsEvent?.kind == rust_lyrics_event.LyricsEventKind.updated,
    lyrics: lyricsEvent?.kind == rust_lyrics_event.LyricsEventKind.updated
        ? _lyricsFromDto(lyricsEvent!.updated)
        : null,
    audio: audio == null ? null : _audioPatchFromEvent(audio),
    libraryMeta: libraryEvents?.changed == null
        ? null
        : _libraryMetaFromChanged(libraryEvents!.changed!),
    scanProgress: libraryEvents?.scanProgress == null
        ? null
        : ScanProgress(
            phase: libraryEvents!.scanProgress!.phase,
            scanned: libraryEvents.scanProgress!.scanned,
            total: libraryEvents.scanProgress!.total,
          ),
    scanFinishedCancelled: libraryEvents?.scanCancelled,
    tagSaved: tagsEvent?.saved == null
        ? null
        : TagSaved(
            written: tagsEvent!.saved!.written,
            failed: tagsEvent.saved!.failed,
            firstPath: tagsEvent.saved!.firstPath,
          ),
    missingTracks: libraryEvents?.missingTracks == null
        ? null
        : MissingTracks(
            count: libraryEvents!.missingTracks!.count,
            roots: libraryEvents.missingTracks!.roots,
          ),
    lyricsBatchProgress:
        lyricsEvent?.kind == rust_lyrics_event.LyricsEventKind.batchProgress
        ? _lyricsBatchProgressFromDto(lyricsEvent!.batchProgress!)
        : null,
    lyricsBatchFinished:
        lyricsEvent?.kind == rust_lyrics_event.LyricsEventKind.batchFinished
        ? _lyricsBatchSummaryFromDto(lyricsEvent!.batchFinished!)
        : null,
    artistPictureChanged: artistPicture == null
        ? null
        : ArtistPictureChanged(
            artistKey: artistPicture.artistKey,
            path: artistPicture.path,
            custom: artistPicture.custom,
          ),
    settingsChanged:
        settings?.kind == rust_settings_event.SettingsEventKind.saved,
    collectionsChanged:
        collections?.kind == rust_collections.CollectionsEventKind.updated ||
        collections?.kind == rust_collections.CollectionsEventKind.likedChanged,
    statsChanged:
        collections?.kind == rust_collections.CollectionsEventKind.statsUpdated,
    listensChanged: history?.listensChanged == null
        ? null
        : ListensChanged(
            version: history!.listensChanged!.version,
            count: history.listensChanged!.count,
          ),
    recapDue: history?.recapDue == null
        ? null
        : recapPeriodFromDto(history!.recapDue!),
    recapReady: history?.recapReady == null
        ? null
        : RecapReady(
            request: history!.recapReady!.request,
            period: recapPeriodFromDto(history.recapReady!.period),
          ),
    listenImportDone: history?.importDone == null
        ? null
        : ListenImportDone(
            files: history!.importDone!.files
                .map(
                  (rust_history_event.ImportFileReport file) =>
                      ImportFileReport(
                        name: file.name,
                        format: file.format,
                        listens: file.listens,
                        skipped: file.skipped,
                        error: file.error,
                      ),
                )
                .toList(growable: false),
            added: history.importDone!.added,
            duplicates: history.importDone!.duplicates,
            matched: history.importDone!.matched,
          ),
    // B1: the engine's signal handlers emit `WindowCommand(Quit)` and then
    // `ShutdownComplete`. Both must reach the app: the first drives the shutdown, the second is
    // the point where session/listen/settings files are written and the process may exit.
    quitRequested:
        platform?.kind == rust_platform.PlatformEventKind.windowCommand &&
        platform?.window == rust_platform.WindowAction.quit,
    windowAction:
        platform?.kind == rust_platform.PlatformEventKind.windowCommand &&
            platform?.window != null
        ? _windowAction(platform!.window!)
        : null,
    engineStopped:
        engine?.kind == rust_engine_event.EngineEventKind.shutdownComplete,
    notice: engine?.notice == null
        ? null
        : Notice(
            level: _noticeLevel(engine!.notice!.kind),
            text: engine.notice!.text,
            code: engine.notice!.code == null
                ? null
                : _noticeCode(engine.notice!.code!),
            params: engine.notice!.params
                .map(
                  (rust_engine_event.NoticeParamDto param) =>
                      NoticeParam(key: param.key, value: param.value),
                )
                .toList(),
          ),
    outputDeviceLost: audio?.outputDeviceLost == null
        ? null
        : OutputDeviceLost(
            deviceId: audio!.outputDeviceLost!.deviceId,
            deviceName: audio.outputDeviceLost!.deviceName,
          ),
    undo: engine?.undo == null ? null : _undoFromDto(engine!.undo!),
    undoExpiredToken: engine?.expiredToken,
    devices: audio?.devices == null
        ? null
        : audio!.devices!
              .map((rust_audio.DeviceOption d) => _deviceFromDto(d))
              .toList(growable: false),
    directStatus: audio?.directStatus == null
        ? null
        : _directStatusFromDto(audio!.directStatus!),
    streamInfoChanged: audio?.kind == rust_audio.AudioEventKind.streamInfo,
    streamInfo: audio?.streamInfo == null
        ? null
        : _streamInfoFromDto(audio!.streamInfo!),
    accent: transport?.accent == null
        ? null
        : _accentFromDto(transport!.accent!),
    systemDark:
        platform?.kind == rust_platform.PlatformEventKind.systemColorScheme
        ? platform!.dark
        : null,
    trayAvailable:
        platform?.kind == rust_platform.PlatformEventKind.trayAvailable
        ? platform!.trayAvailable
        : null,
    power: platform?.power == null ? null : _powerTierFromDto(platform!.power!),
    discordStatus: platform?.discord == null
        ? null
        : _discordFromDto(platform!.discord!),
    ytmAuth: _ytmAuthFromEvent(ytmEvent),
    ytmAuthImporting:
        ytmEvent?.kind == rust_ytm_event.YtmEventKind.authImporting
        ? ytmEvent?.authImporting
        : null,
    ytmResolvingChanged:
        ytmEvent?.kind == rust_ytm_event.YtmEventKind.resolving,
    ytmResolving: ytmEvent?.kind == rust_ytm_event.YtmEventKind.resolving
        ? ytmEvent?.resolving
        : null,
    ytmVideo: _ytmVideoFromEvent(ytmEvent),
  );
}

QueueState _queueFromEvent(rust_transport.QueueChangedDto dto) {
  final QueueRef? current = dto.current == null
      ? null
      : _queueRefFromDto(dto.current!);
  return QueueState(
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
    sourceTitle: dto.source?.descriptor.title,
    sourceKnown: dto.source != null,
    sourceCursor:
        dto.sourceCursor ??
        dto.source?.cursor ??
        (current?.section == QueueSection.source ? current!.index : null),
    upcomingSourceStart: dto.upcomingSourceStart,
    currentRef: current,
  );
}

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
        bitPerfectReasons: status.bitPerfectReasons
            .map(_bitPerfectReason)
            .toList(),
      );
    case rust_audio.AudioEventKind.devicesUpdated:
    case rust_audio.AudioEventKind.streamInfo:
    case rust_audio.AudioEventKind.outputDeviceLost:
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

UndoAvailable _undoFromDto(rust_engine_event.UndoAvailableDto dto) =>
    UndoAvailable(
      kind: switch (dto.kind) {
        rust.UndoKind.removeFromQueue => UndoKind.removeFromQueue,
        rust.UndoKind.clearQueue => UndoKind.clearQueue,
        rust.UndoKind.moveInQueue => UndoKind.moveInQueue,
        rust.UndoKind.deletePlaylist => UndoKind.deletePlaylist,
      },
      token: dto.token,
      expiresAtMs: dto.expiresAtMs,
    );

NoticeCode _noticeCode(rust_engine_event.NoticeCode code) => switch (code) {
  rust_engine_event.NoticeCode.scanFinished => NoticeCode.scanFinished,
  rust_engine_event.NoticeCode.scanFailed => NoticeCode.scanFailed,
  rust_engine_event.NoticeCode.scanCancelled => NoticeCode.scanCancelled,
  rust_engine_event.NoticeCode.scanInProgress => NoticeCode.scanInProgress,
  rust_engine_event.NoticeCode.missingTracks => NoticeCode.missingTracks,
  rust_engine_event.NoticeCode.libraryError => NoticeCode.libraryError,
  rust_engine_event.NoticeCode.replayGainFinished =>
    NoticeCode.replayGainFinished,
  rust_engine_event.NoticeCode.replayGainCancelled =>
    NoticeCode.replayGainCancelled,
  rust_engine_event.NoticeCode.replayGainFailed => NoticeCode.replayGainFailed,
  rust_engine_event.NoticeCode.replayGainNotAvailable =>
    NoticeCode.replayGainNotAvailable,
  rust_engine_event.NoticeCode.replayGainEmpty => NoticeCode.replayGainEmpty,
  rust_engine_event.NoticeCode.replayGainAlbumNotFound =>
    NoticeCode.replayGainAlbumNotFound,
  rust_engine_event.NoticeCode.replayGainStarted =>
    NoticeCode.replayGainStarted,
  rust_engine_event.NoticeCode.lyricsSaved => NoticeCode.lyricsSaved,
  rust_engine_event.NoticeCode.lyricsNotSaved => NoticeCode.lyricsNotSaved,
  rust_engine_event.NoticeCode.lyricsBatchFinished =>
    NoticeCode.lyricsBatchFinished,
  rust_engine_event.NoticeCode.lyricsBatchCancelled =>
    NoticeCode.lyricsBatchCancelled,
  rust_engine_event.NoticeCode.coverSet => NoticeCode.coverSet,
  rust_engine_event.NoticeCode.coverFailed => NoticeCode.coverFailed,
  rust_engine_event.NoticeCode.artistPictureSet => NoticeCode.artistPictureSet,
  rust_engine_event.NoticeCode.artistPictureReset =>
    NoticeCode.artistPictureReset,
  rust_engine_event.NoticeCode.artistPictureRefreshed =>
    NoticeCode.artistPictureRefreshed,
  rust_engine_event.NoticeCode.artistPictureNotFound =>
    NoticeCode.artistPictureNotFound,
  rust_engine_event.NoticeCode.artistPictureFailed =>
    NoticeCode.artistPictureFailed,
  rust_engine_event.NoticeCode.artistPicturesCleared =>
    NoticeCode.artistPicturesCleared,
  rust_engine_event.NoticeCode.backupExported => NoticeCode.backupExported,
  rust_engine_event.NoticeCode.playlistExported => NoticeCode.playlistExported,
  rust_engine_event.NoticeCode.exportFailed => NoticeCode.exportFailed,
  rust_engine_event.NoticeCode.backupImported => NoticeCode.backupImported,
  rust_engine_event.NoticeCode.playlistImported => NoticeCode.playlistImported,
  rust_engine_event.NoticeCode.importFailed => NoticeCode.importFailed,
  rust_engine_event.NoticeCode.importEmpty => NoticeCode.importEmpty,
  rust_engine_event.NoticeCode.importInProgress => NoticeCode.importInProgress,
  rust_engine_event.NoticeCode.playlistDeleted => NoticeCode.playlistDeleted,
  rust_engine_event.NoticeCode.outputDeviceLost => NoticeCode.outputDeviceLost,
  rust_engine_event.NoticeCode.outputSwitchFailed =>
    NoticeCode.outputSwitchFailed,
  rust_engine_event.NoticeCode.audioEngineFailed =>
    NoticeCode.audioEngineFailed,
  rust_engine_event.NoticeCode.playbackFailed => NoticeCode.playbackFailed,
  rust_engine_event.NoticeCode.crossfadeFailed => NoticeCode.crossfadeFailed,
  rust_engine_event.NoticeCode.directVolumeLocked =>
    NoticeCode.directVolumeLocked,
  rust_engine_event.NoticeCode.tracksQueued => NoticeCode.tracksQueued,
  rust_engine_event.NoticeCode.tagsSaved => NoticeCode.tagsSaved,
  rust_engine_event.NoticeCode.tagsSaveFailed => NoticeCode.tagsSaveFailed,
  rust_engine_event.NoticeCode.listensImported => NoticeCode.listensImported,
  rust_engine_event.NoticeCode.listensExported => NoticeCode.listensExported,
  rust_engine_event.NoticeCode.listensImportFailed =>
    NoticeCode.listensImportFailed,
};
