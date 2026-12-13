/// The settings and equalizer side of the bridge surface (WP5.5), split out of
/// `bridge_api.dart` for the file-size rule (§3.8 Dart rule 3).
library;

import 'package:azurose/core/bridge/settings_models.dart';

/// Settings reads/writes and the parametric equalizer (WP5.5).
///
/// The whole-struct [settings]/[saveSettings] pair mirrors the Rust settings API. The fields
/// the engine owns outright (`replay_gain`, `crossfade_seconds`, `eq_enabled`, `audio_device`,
/// `library_folders`, the PEQ profiles) keep their live value over a save, so the dedicated
/// commands below ([setReplayGain], [setCrossfadeSeconds], [setEqEnabled], [selectOutput],
/// the PEQ mutations and the folder actions) are the only way to change them; the settings
/// controller sends both so the saved file and the live engine agree.
abstract interface class SettingsBridge {
  /// The engine's live settings, read from the coordinator itself (never a stale event copy).
  Future<AppSettings> settings();

  /// Saves the whole settings struct through `Settings::Update`; engine-owned fields keep
  /// their live values (see the class doc).
  Future<void> saveSettings(AppSettings settings);

  /// Sets the ReplayGain mode (`Audio::SetReplayGain`).
  Future<void> setReplayGain(ReplayGainMode mode);

  /// Sets the crossfade length in seconds (`Audio::SetCrossfadeSeconds`); the engine
  /// normalises values outside its choices to off.
  Future<void> setCrossfadeSeconds(int seconds);

  /// Turns parametric EQ on or off (`Audio::SetEqEnabled`).
  Future<void> setEqEnabled(bool enabled);

  /// Selects an output by its setting string (`auto`, a sink name, or an `alsa/hw:` id).
  Future<void> selectOutput(String device);

  /// Re-queries the output devices (`Audio::RefreshDevices`); the list arrives as an event.
  Future<void> refreshDevices();

  /// The PEQ profile playback currently uses.
  Future<PeqProfile> currentPeqProfile();

  /// Every saved PEQ profile, in settings order.
  Future<List<PeqProfile>> peqProfiles();

  /// The built-in presets, in menu order.
  Future<List<PeqProfile>> builtinPeqPresets();

  /// The flat (0 dB) profile, the editor's starting point.
  Future<PeqProfile> flatPeqProfile();

  /// Samples the combined response of [profile] at [points] log-spaced frequencies in
  /// `[minHz, maxHz]`, summed in Rust so overlapping bands interact, together with the
  /// preamp actually applied (the computed auto preamp when auto is on).
  Future<PeqCurve> peqResponseCurve(
    PeqProfile profile, {
    int points = 160,
    double minHz = 20,
    double maxHz = 20000,
  });

  /// Makes [profile] the live profile without enabling EQ and without a settings event:
  /// the editor's per-edit path.
  Future<void> applyPeqProfile(PeqProfile profile);

  /// Saves [profile] under its name and makes it live.
  Future<void> savePeqProfile(PeqProfile profile);

  /// Deletes the saved profile called [name] (case-insensitive in the engine).
  Future<void> deletePeqProfile(String name);

  /// Imports an Equalizer APO / AutoEQ file and makes it live; the outcome arrives as a
  /// notice plus a settings-saved event.
  Future<void> importPeqFile(String path);

  /// Writes [profile] to [dest] as an Equalizer APO text file.
  Future<void> exportPeqFile(PeqProfile profile, String dest);

  /// Starts a library-wide ReplayGain scan (`Library::ScanReplayGain`).
  Future<void> scanReplayGain();

  /// Stops a running ReplayGain scan.
  Future<void> cancelReplayGain();

  /// Drops cached album covers and extracts them again (`Library::ResyncCovers`).
  Future<void> resyncCovers();

  /// Adds library folders and scans them (`Library::ScanFolders`).
  Future<void> scanFolders(List<String> paths);

  /// Adds audio files and scans them (`Library::ScanFiles`).
  Future<void> scanFiles(List<String> paths);

  /// Removes one library folder (`Library::RemoveFolder`).
  Future<void> removeLibraryFolder(String path);

  /// Writes a full backup ZIP (playlists, favorites, settings, listens) to [dest].
  Future<void> exportBackupZip(String dest);

  /// Imports a backup ZIP; [replace] false merges, true replaces every collection
  /// (the UI must confirm replace first, UX_SPEC §8.3).
  Future<void> importBackupZip(String path, {required bool replace});

  /// Imports one M3U/M3U8 playlist file.
  Future<void> importPlaylistM3u(String path);

  /// Merges listening history from provider export files.
  Future<void> importListens(List<String> paths);

  /// Writes the whole listening history to [dest] (JSON Lines, or CSV when [csv]).
  Future<void> exportListens(String dest, {required bool csv});

  /// Deletes the whole listening history; irreversible, the UI confirms first (§8.3).
  Future<void> clearListens();

  /// The total recorded listens, for the clear-history confirmation count (§8.3).
  Future<int> listensTotal();
}
