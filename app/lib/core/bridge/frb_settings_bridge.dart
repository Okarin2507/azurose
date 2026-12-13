/// The settings side of the frb bridge: the whole settings struct, the engine-owned field
/// commands, the PEQ editor surface and the settings-screen actions (WP5.5).
///
/// Kept out of `frb_bridge.dart` so each file stays inside the §3.8 size limits; the generated
/// DTOs are mapped here, exactly like the rest of the bridge.
library;

import 'dart:typed_data' show Float64List;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/audio.dart' as rust_audio;
import 'package:azurose/src/rust/api/library.dart' as rust_library;
import 'package:azurose/src/rust/api/peq.dart' as rust_peq;
import 'package:azurose/src/rust/api/player.dart' as rust_player;
import 'package:azurose/src/rust/api/playlists.dart' as rust_playlists;
import 'package:azurose/src/rust/api/settings.dart' as rust_settings;
import 'package:azurose/src/rust/api/stats.dart' as rust_stats;

/// The settings methods of `FrbBridge`.
mixin FrbSettingsBridge implements Bridge {
  @override
  Future<AppSettings> settings() async =>
      _appSettingsFromDto(await rust_settings.settings());

  @override
  Future<void> saveSettings(AppSettings settings) =>
      rust_settings.saveSettings(settings: _settingsDto(settings));

  @override
  Future<void> setReplayGain(ReplayGainMode mode) =>
      rust_audio.setReplayGain(mode: mode.settingValue);

  @override
  Future<void> setCrossfadeSeconds(int seconds) =>
      rust_audio.setCrossfadeSeconds(seconds: seconds);

  @override
  Future<void> setEqEnabled(bool enabled) =>
      rust_peq.setEqEnabled(enabled: enabled);

  @override
  Future<void> selectOutput(String device) =>
      rust_audio.selectOutput(device: device);

  @override
  Future<void> refreshDevices() =>
      rust_player.send(command: rust_player.EngineCommand.refreshDevices);

  @override
  Future<PeqProfile> currentPeqProfile() async =>
      _peqProfileFromDto(await rust_peq.currentProfile());

  @override
  Future<List<PeqProfile>> peqProfiles() async => (await rust_peq.peqProfiles())
      .map(_peqProfileFromDto)
      .toList(growable: false);

  @override
  Future<List<PeqProfile>> builtinPeqPresets() async =>
      (await rust_peq.builtinPresets())
          .map(_peqProfileFromDto)
          .toList(growable: false);

  @override
  Future<PeqProfile> flatPeqProfile() async =>
      _peqProfileFromDto(await rust_peq.flatProfile());

  @override
  Future<List<PeqCurvePoint>> peqResponseCurve(
    PeqProfile profile, {
    int points = 160,
    double minHz = 20,
    double maxHz = 20000,
  }) async {
    final List<rust_peq.PeqCurvePoint> curve = await rust_peq.responseCurve(
      profile: _peqProfileDto(profile),
      points: points,
      minHz: minHz,
      maxHz: maxHz,
    );
    return curve
        .map(
          (rust_peq.PeqCurvePoint point) =>
              PeqCurvePoint(freqHz: point.freqHz, db: point.db),
        )
        .toList(growable: false);
  }

  @override
  Future<void> applyPeqProfile(PeqProfile profile) =>
      rust_peq.applyPeqProfile(profile: _peqProfileDto(profile));

  @override
  Future<void> savePeqProfile(PeqProfile profile) =>
      rust_peq.savePeqProfile(profile: _peqProfileDto(profile));

  @override
  Future<void> deletePeqProfile(String name) =>
      rust_peq.deletePeqProfile(name: name);

  @override
  Future<void> importPeqFile(String path) => rust_peq.importPeqFile(path: path);

  @override
  Future<void> exportPeqFile(PeqProfile profile, String dest) =>
      rust_peq.exportPeqFile(profile: _peqProfileDto(profile), dest: dest);

  @override
  Future<void> scanReplayGain() => rust_library.scanReplayGain();

  @override
  Future<void> cancelReplayGain() => rust_library.cancelReplayGain();

  @override
  Future<void> resyncCovers() => rust_library.resyncCovers();

  @override
  Future<void> scanFolders(List<String> paths) =>
      rust_library.scanFolders(paths: paths);

  @override
  Future<void> scanFiles(List<String> paths) =>
      rust_library.scanFiles(paths: paths);

  @override
  Future<void> removeLibraryFolder(String path) =>
      rust_library.removeFolder(path: path);

  @override
  Future<void> exportBackupZip(String dest) =>
      rust_playlists.exportCollectionsZip(dest: dest);

  @override
  Future<void> importBackupZip(String path, {required bool replace}) =>
      rust_playlists.importCollectionsZip(path: path, replace: replace);

  @override
  Future<void> importPlaylistM3u(String path) =>
      rust_playlists.importPlaylistM3U(path: path);

  @override
  Future<void> importListens(List<String> paths) =>
      rust_stats.importListens(paths: paths);

  @override
  Future<void> exportListens(String dest, {required bool csv}) =>
      rust_stats.exportListens(dest: dest, csv: csv);

  @override
  Future<void> clearListens() => rust_stats.clearListens();

  @override
  Future<int> listensTotal() async {
    final rust_stats.StatsPage page = await rust_stats.stats(
      offset: 0,
      limit: 1,
    );
    return page.total;
  }
}

AppSettings _appSettingsFromDto(rust_settings.SettingsDto dto) => AppSettings(
  volume: dto.volume,
  audioDevice: dto.audioDevice,
  librarySort: dto.librarySort,
  replayGain: ReplayGainMode.fromSetting(dto.replayGain),
  libraryFolders: List<String>.from(dto.libraryFolders),
  minimizeToTray: dto.minimizeToTray,
  sidebarVisible: dto.sidebarVisible,
  showTitlebar: dto.showTitlebar,
  crossfadeSeconds: dto.crossfadeSeconds,
  eqEnabled: dto.eqEnabled,
  eqPreset: dto.eqPreset,
  eqGains: dto.eqGains.toList(growable: false),
  watchFolders: dto.watchFolders,
  scanOnStartup: dto.scanOnStartup,
  autoReplayGain: dto.autoReplayGain,
  listeningStats: dto.listeningStats,
  recapPopups: dto.recapPopups,
  recapSeenMonth: dto.recapSeenMonth,
  recapSeenYear: dto.recapSeenYear,
  accentFromCover: dto.accentFromCover,
  colorScheme: switch (dto.colorScheme) {
    rust_settings.ColorSchemePref.system => ColorSchemePreference.system,
    rust_settings.ColorSchemePref.dark => ColorSchemePreference.dark,
    rust_settings.ColorSchemePref.light => ColorSchemePreference.light,
  },
  miniX: dto.miniX,
  miniY: dto.miniY,
  libraryView: dto.libraryView,
  gpuPreference: switch (dto.gpuPreference) {
    rust_settings.GpuPreference.igpu => GpuPreference.igpu,
    rust_settings.GpuPreference.dgpu => GpuPreference.dgpu,
  },
  displayBackend: switch (dto.displayBackend) {
    rust_settings.DisplayBackend.auto => DisplayBackendPref.auto,
    rust_settings.DisplayBackend.wayland => DisplayBackendPref.wayland,
    rust_settings.DisplayBackend.x11 => DisplayBackendPref.x11,
  },
  enableAnimations: dto.enableAnimations,
  directVolumeBridge: switch (dto.directVolumeBridge) {
    rust_settings.DirectVolumeBridge.virtualSink =>
      DirectVolumeBridge.virtualSink,
    rust_settings.DirectVolumeBridge.hardwareOnly =>
      DirectVolumeBridge.hardwareOnly,
  },
  enableTray: dto.enableTray,
  enableDiscordRpc: dto.enableDiscordRpc,
  discordClientId: dto.discordClientId,
  discordFetchArtwork: dto.discordFetchArtwork,
  artworkItunes: dto.artworkItunes,
  artworkDeezer: dto.artworkDeezer,
  artworkMusicbrainz: dto.artworkMusicbrainz,
  artworkDiscogs: dto.artworkDiscogs,
  discogsToken: dto.discogsToken,
  artistDeezer: dto.artistDeezer,
  artistNetease: dto.artistNetease,
  artistTheaudiodb: dto.artistTheaudiodb,
  theaudiodbKey: dto.theaudiodbKey,
  artistFanart: dto.artistFanart,
  fanartKey: dto.fanartKey,
  artistDiscogs: dto.artistDiscogs,
  lyricsLrclib: dto.lyricsLrclib,
  lyricsNetease: dto.lyricsNetease,
  lyricsKugou: dto.lyricsKugou,
  lyricsOvh: dto.lyricsOvh,
  ytmEnabled: dto.ytmEnabled,
  ytmQuality: switch (dto.ytmQuality) {
    rust_settings.YtmQuality.low => YtmQuality.low,
    rust_settings.YtmQuality.normal => YtmQuality.normal,
    rust_settings.YtmQuality.high => YtmQuality.high,
  },
  ytmAutoplayRadio: dto.ytmAutoplayRadio,
  ytmDiscordButton: dto.ytmDiscordButton,
  ytmConnectBannerDismissed: dto.ytmConnectBannerDismissed,
  ytmVideoMaxHeight: switch (dto.ytmVideoMaxHeight) {
    rust_settings.YtmVideoMaxHeight.p480 => YtmVideoMaxHeight.p480,
    rust_settings.YtmVideoMaxHeight.p720 => YtmVideoMaxHeight.p720,
    rust_settings.YtmVideoMaxHeight.p1080 => YtmVideoMaxHeight.p1080,
  },
  ytmVideoPanelHidden: dto.ytmVideoPanelHidden,
  ytmVideoPanelHintShown: dto.ytmVideoPanelHintShown,
);

rust_settings.SettingsDto _settingsDto(AppSettings s) =>
    rust_settings.SettingsDto(
      volume: s.volume,
      audioDevice: s.audioDevice,
      librarySort: s.librarySort,
      replayGain: s.replayGain.settingValue,
      libraryFolders: List<String>.from(s.libraryFolders),
      minimizeToTray: s.minimizeToTray,
      sidebarVisible: s.sidebarVisible,
      showTitlebar: s.showTitlebar,
      crossfadeSeconds: s.crossfadeSeconds,
      eqEnabled: s.eqEnabled,
      eqPreset: s.eqPreset,
      eqGains: Float64List.fromList(s.eqGains),
      watchFolders: s.watchFolders,
      scanOnStartup: s.scanOnStartup,
      autoReplayGain: s.autoReplayGain,
      listeningStats: s.listeningStats,
      recapPopups: s.recapPopups,
      recapSeenMonth: s.recapSeenMonth,
      recapSeenYear: s.recapSeenYear,
      accentFromCover: s.accentFromCover,
      colorScheme: switch (s.colorScheme) {
        ColorSchemePreference.system => rust_settings.ColorSchemePref.system,
        ColorSchemePreference.dark => rust_settings.ColorSchemePref.dark,
        ColorSchemePreference.light => rust_settings.ColorSchemePref.light,
      },
      miniX: s.miniX,
      miniY: s.miniY,
      libraryView: s.libraryView,
      gpuPreference: switch (s.gpuPreference) {
        GpuPreference.igpu => rust_settings.GpuPreference.igpu,
        GpuPreference.dgpu => rust_settings.GpuPreference.dgpu,
      },
      displayBackend: switch (s.displayBackend) {
        DisplayBackendPref.auto => rust_settings.DisplayBackend.auto,
        DisplayBackendPref.wayland => rust_settings.DisplayBackend.wayland,
        DisplayBackendPref.x11 => rust_settings.DisplayBackend.x11,
      },
      enableAnimations: s.enableAnimations,
      directVolumeBridge: switch (s.directVolumeBridge) {
        DirectVolumeBridge.virtualSink =>
          rust_settings.DirectVolumeBridge.virtualSink,
        DirectVolumeBridge.hardwareOnly =>
          rust_settings.DirectVolumeBridge.hardwareOnly,
      },
      enableTray: s.enableTray,
      enableDiscordRpc: s.enableDiscordRpc,
      discordClientId: s.discordClientId,
      discordFetchArtwork: s.discordFetchArtwork,
      artworkItunes: s.artworkItunes,
      artworkDeezer: s.artworkDeezer,
      artworkMusicbrainz: s.artworkMusicbrainz,
      artworkDiscogs: s.artworkDiscogs,
      discogsToken: s.discogsToken,
      artistDeezer: s.artistDeezer,
      artistNetease: s.artistNetease,
      artistTheaudiodb: s.artistTheaudiodb,
      theaudiodbKey: s.theaudiodbKey,
      artistFanart: s.artistFanart,
      fanartKey: s.fanartKey,
      artistDiscogs: s.artistDiscogs,
      lyricsLrclib: s.lyricsLrclib,
      lyricsNetease: s.lyricsNetease,
      lyricsKugou: s.lyricsKugou,
      lyricsOvh: s.lyricsOvh,
      ytmEnabled: s.ytmEnabled,
      ytmQuality: switch (s.ytmQuality) {
        YtmQuality.low => rust_settings.YtmQuality.low,
        YtmQuality.normal => rust_settings.YtmQuality.normal,
        YtmQuality.high => rust_settings.YtmQuality.high,
      },
      ytmAutoplayRadio: s.ytmAutoplayRadio,
      ytmDiscordButton: s.ytmDiscordButton,
      ytmConnectBannerDismissed: s.ytmConnectBannerDismissed,
      ytmVideoMaxHeight: switch (s.ytmVideoMaxHeight) {
        YtmVideoMaxHeight.p480 => rust_settings.YtmVideoMaxHeight.p480,
        YtmVideoMaxHeight.p720 => rust_settings.YtmVideoMaxHeight.p720,
        YtmVideoMaxHeight.p1080 => rust_settings.YtmVideoMaxHeight.p1080,
      },
      ytmVideoPanelHidden: s.ytmVideoPanelHidden,
      ytmVideoPanelHintShown: s.ytmVideoPanelHintShown,
    );

PeqProfile _peqProfileFromDto(rust_peq.PeqProfileDto dto) => PeqProfile(
  name: dto.name,
  preamp: dto.preamp,
  autoPreamp: dto.autoPreamp,
  effectivePreamp: dto.effectivePreamp,
  bands: dto.bands
      .map(
        (rust_peq.PeqBandDto band) => PeqBand(
          enabled: band.enabled,
          filterType: switch (band.filterType) {
            rust_peq.PeqFilterType.pk => PeqFilterType.pk,
            rust_peq.PeqFilterType.lsq => PeqFilterType.lsq,
            rust_peq.PeqFilterType.hsq => PeqFilterType.hsq,
            rust_peq.PeqFilterType.lp => PeqFilterType.lp,
            rust_peq.PeqFilterType.hp => PeqFilterType.hp,
          },
          freq: band.freq,
          gain: band.gain,
          q: band.q,
        ),
      )
      .toList(growable: false),
);

rust_peq.PeqProfileDto _peqProfileDto(PeqProfile profile) =>
    rust_peq.PeqProfileDto(
      name: profile.name,
      preamp: profile.preamp,
      autoPreamp: profile.autoPreamp,
      effectivePreamp: profile.effectivePreamp,
      bands: profile.bands
          .map(
            (PeqBand band) => rust_peq.PeqBandDto(
              enabled: band.enabled,
              filterType: switch (band.filterType) {
                PeqFilterType.pk => rust_peq.PeqFilterType.pk,
                PeqFilterType.lsq => rust_peq.PeqFilterType.lsq,
                PeqFilterType.hsq => rust_peq.PeqFilterType.hsq,
                PeqFilterType.lp => rust_peq.PeqFilterType.lp,
                PeqFilterType.hp => rust_peq.PeqFilterType.hp,
              },
              freq: band.freq,
              gain: band.gain,
              q: band.q,
            ),
          )
          .toList(growable: false),
    );
