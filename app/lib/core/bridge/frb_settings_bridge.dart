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

part 'frb_settings_dto.dart';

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
  Future<PeqCurve> peqResponseCurve(
    PeqProfile profile, {
    int points = 160,
    double minHz = 20,
    double maxHz = 20000,
  }) async {
    final rust_peq.PeqCurve curve = await rust_peq.responseCurve(
      profile: _peqProfileDto(profile),
      points: points,
      minHz: minHz,
      maxHz: maxHz,
    );
    return PeqCurve(
      points: curve.points
          .map(
            (rust_peq.PeqCurvePoint point) =>
                PeqCurvePoint(freqHz: point.freqHz, db: point.db),
          )
          .toList(growable: false),
      effectivePreamp: curve.effectivePreamp,
    );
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
    // The true listen count (ListenStore length), not the distinct-track stats rows.
    final int count = await rust_stats.listensCount();
    return count;
  }
}
