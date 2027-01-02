/// The settings state and every write the settings screens make.
///
/// Reads go through `Bridge.settings()` (the engine coordinator's live copy, never a stale
/// event). Writes are whole-struct saves (UX_SPEC §6: one `Settings::Update` per change,
/// optimistic state first, reverted on failure so the page can offer Retry, §8.1 S13).
/// Engine-owned fields (`replay_gain`, `crossfade_seconds`, `eq_enabled`, `audio_device`)
/// keep their live value over a save, so their setters send the dedicated bridge command
/// first and then save the whole struct with the new value.
///
/// A `Settings::Saved` from another surface (the first-close prompt, the audio panel)
/// arrives as a settings-generation bump in the projection store; the controller re-reads
/// then, so two surfaces never fight over one copy.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_documents.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Outcome of [SettingsController.ensureAndroidAudioAccess].
enum AndroidAudioAccessResult {
  /// Runtime permission was granted and the library feed refreshed.
  granted,

  /// The media permission was denied (or the plugin is unavailable).
  denied,

  /// Permission was granted, but the library feed refresh failed.
  refreshFailed,
}

/// The settings controller.
final class SettingsController extends AsyncNotifier<AppSettings> {
  Bridge get _bridge => ref.read(bridgeProvider);

  @override
  Future<AppSettings> build() async {
    ref.listen<int>(
      projectionProvider.select(
        (ProjectionState state) => state.snapshot?.settingsGeneration ?? 0,
      ),
      (int? previous, int next) {
        if (previous != null && next != previous) {
          unawaited(_reload());
        }
      },
    );
    return _bridge.settings();
  }

  Future<void> _reload() async {
    try {
      state = AsyncData<AppSettings>(await _bridge.settings());
    } on Object catch (error) {
      debugPrint('SettingsController.reload failed: $error');
    }
  }

  /// Saves [next] optimistically; on failure the previous settings are restored and false
  /// is returned so the surface can show "Couldn't save settings" with Retry (§8.1 S13).
  Future<bool> save(AppSettings next) async {
    final AppSettings? current = state.value;
    if (current == null) {
      return false;
    }
    state = AsyncData<AppSettings>(next);
    try {
      await _bridge.saveSettings(next);
      return true;
    } on Object catch (error) {
      debugPrint('SettingsController.save failed: $error');
      state = AsyncData<AppSettings>(current);
      return false;
    }
  }

  /// Applies a [change] to the current settings and saves the result (see [save]).
  Future<bool> apply(AppSettings Function(AppSettings current) change) {
    final AppSettings? current = state.value;
    if (current == null) {
      return Future<bool>.value(false);
    }
    return save(change(current));
  }

  /// Sets the ReplayGain mode: dedicated command first, then the whole-struct save.
  Future<bool> setReplayGain(ReplayGainMode mode) => _dedicated(
    () => _bridge.setReplayGain(mode),
    (AppSettings s) => s.copyWith(replayGain: mode),
  );

  /// Sets the crossfade length: dedicated command first, then the whole-struct save.
  Future<bool> setCrossfadeSeconds(int seconds) => _dedicated(
    () => _bridge.setCrossfadeSeconds(seconds),
    (AppSettings s) => s.copyWith(crossfadeSeconds: seconds),
  );

  /// Turns parametric EQ on or off: dedicated command first, then the save.
  Future<bool> setEqEnabled(bool enabled) => _dedicated(
    () => _bridge.setEqEnabled(enabled),
    (AppSettings s) => s.copyWith(eqEnabled: enabled),
  );

  /// Selects an output device: dedicated command first, then the save.
  Future<bool> selectOutput(String device) => _dedicated(
    () => _bridge.selectOutput(device),
    (AppSettings s) => s.copyWith(audioDevice: device),
  );

  Future<bool> _dedicated(
    Future<void> Function() command,
    AppSettings Function(AppSettings current) change,
  ) async {
    try {
      await command();
    } on Object catch (error) {
      debugPrint('SettingsController command failed: $error');
      return false;
    }
    return apply(change);
  }

  // ---------------------------------------------------------------------------------------------
  // Screen actions (UX_SPEC §6.2): fire-and-forget commands whose outcome arrives as
  // events and notices; a thrown bridge error reports false to the surface.
  // ---------------------------------------------------------------------------------------------

  /// Re-queries the output devices.
  Future<bool> refreshDevices() => _fire(_bridge.refreshDevices);

  /// Rescans every library folder (also F5). On Android every user rescan
  /// re-gathers the MediaStore/SAF feed first (`refreshLibraryFeed`, WP6.4);
  /// iOS makes sure the Documents folder is a library folder; Linux keeps the
  /// bare engine command.
  Future<bool> rescanLibrary() async {
    if (ref.read(capabilitiesProvider).isAndroid) {
      final bool? refreshed = await AndroidPlatform.refreshLibraryFeed();
      if (refreshed != null) {
        return refreshed;
      }
    }
    if (ref.read(capabilitiesProvider).isIos) {
      if (!await _fire(() => rescanIosLibrary(_bridge))) {
        return false;
      }
      await _reload();
      return true;
    }
    return _fire(_bridge.rescanLibrary);
  }

  /// Android: requests permissions, then refreshes the library feed (WP6.5).
  Future<AndroidAudioAccessResult> ensureAndroidAudioAccess() async {
    final AndroidPermissions? permissions =
        await AndroidPlatform.requestPermissions();
    if (permissions == null || !permissions.audio) {
      return AndroidAudioAccessResult.denied;
    }
    final bool refreshed = await AndroidPlatform.refreshLibraryFeed() ?? false;
    return refreshed
        ? AndroidAudioAccessResult.granted
        : AndroidAudioAccessResult.refreshFailed;
  }

  /// Stops a running library scan.
  Future<bool> cancelScan() => _fire(_bridge.cancelScan);

  /// Starts a library-wide ReplayGain scan.
  Future<bool> scanReplayGainNow() => _fire(_bridge.scanReplayGain);

  /// Stops a running ReplayGain scan.
  Future<bool> cancelReplayGain() => _fire(_bridge.cancelReplayGain);

  /// Signs out of YouTube Music (Settings → Online sources, WP10.2c).
  Future<bool> ytmSignOut() => _fire(_bridge.ytmSignOut);

  /// Dismisses the persisted YouTube Music re-auth notice.
  Future<bool> ytmDismissReauthNotice() =>
      _fire(_bridge.ytmDismissReauthNotice);

  /// Drops cached covers and re-extracts them.
  Future<bool> resyncCovers() => _fire(_bridge.resyncCovers);

  /// Refreshes every auto-fetched artist picture.
  Future<bool> refreshArtistPictures() =>
      _fire(_bridge.refreshAllArtistPictures);

  /// Adds folders and scans them; the settings are re-read afterwards so the folder list
  /// shows them at once.
  Future<bool> addFolders(List<String> paths) async {
    if (!await _fire(() => _bridge.scanFolders(paths))) {
      return false;
    }
    await _reload();
    return true;
  }

  /// Adds files and scans them.
  Future<bool> addFiles(List<String> paths) =>
      _fire(() => _bridge.scanFiles(paths));

  // ---------------------------------------------------------------------------------------------
  // Portal pickers (WP5.8): a cancelled dialog returns empty / null; a missing picker throws
  // [PickerUnavailable] so the surface falls back to typing the path.
  // ---------------------------------------------------------------------------------------------

  /// Picks library folders to add (multi-select).
  Future<List<String>> pickFolders() => _pick(_bridge.pickMusicFolders);

  /// iOS (WP9.6/WP9.7): picks music folders through the Swift document
  /// picker channel. A missing plugin maps to [PickerUnavailable] like a
  /// missing desktop portal so the surface shows its failure snackbar.
  Future<List<String>> pickIosFolders() async {
    final List<String>? roots = await IosPlatform.pickIosMusicFolders();
    if (roots == null) {
      throw const PickerUnavailable();
    }
    return roots;
  }

  /// iOS: picks audio files; the plugin copies them into the Documents folder.
  Future<List<String>> pickIosFiles() async {
    final List<String>? files = await IosPlatform.pickIosMusicFiles();
    if (files == null) {
      throw const PickerUnavailable();
    }
    return files;
  }

  /// iOS: registers the Documents folder (where picked files land) and scans it.
  Future<bool> addIosDocuments() async {
    if (!await _fire(() => scanIosDocuments(_bridge))) {
      return false;
    }
    await _reload();
    return true;
  }

  /// Picks music files to add (multi-select).
  Future<List<String>> pickMusicFiles() => _pick(_bridge.pickMusicFiles);

  /// Picks a playlist / backup file to import.
  Future<String?> pickPlaylistImportFile() =>
      _pick(_bridge.pickPlaylistImportFile);

  /// Picks the backup ZIP destination.
  Future<String?> pickBackupExportFile() =>
      _pick(() => _bridge.pickBackupExportFile('azurose-backup.zip'));

  /// Picks listening-history files to merge (multi-select).
  Future<List<String>> pickListenHistoryFiles() =>
      _pick(_bridge.pickListenHistoryFiles);

  /// Picks the listening-history export destination for [csv]'s format.
  Future<String?> pickListenExportFile({required bool csv}) => _pick(
    () => _bridge.pickListenExportFile(
      csv ? 'azurose-listens.csv' : 'azurose-listens.jsonl',
      csv: csv,
    ),
  );

  /// Picks a PEQ file to import.
  Future<String?> pickPeqImportFile() => _pick(_bridge.pickPeqImportFile);

  /// Picks the PEQ export destination for a profile named [suggestedName].
  /// The portal save dialog appends `.txt` itself when missing (review r1), so the
  /// suggestion carries `.txt` — never `.apo.txt`.
  Future<String?> pickPeqExportFile(String suggestedName) =>
      _pick(() => _bridge.pickPeqExportFile('$suggestedName.txt'));

  Future<T> _pick<T>(Future<T> Function() action) async {
    try {
      return await action();
    } on Object catch (error) {
      if (isFolderPickerUnavailable(error)) {
        throw const PickerUnavailable();
      }
      rethrow;
    }
  }

  /// Removes one library folder, then re-reads so the list updates at once.
  Future<bool> removeFolder(String path) async {
    final bool ios = ref.read(capabilitiesProvider).isIos;
    if (!await _fire(
      () => ios
          ? removeIosFolder(_bridge, path)
          : _bridge.removeLibraryFolder(path),
    )) {
      return false;
    }
    await _reload();
    return true;
  }

  /// Writes a backup ZIP to [dest].
  Future<bool> exportBackup(String dest) =>
      _fire(() => _bridge.exportBackupZip(dest));

  /// Imports a backup ZIP as a merge (Replace stays hidden until GAP-B5, §6.2 group 9).
  Future<bool> importBackup(String path) =>
      _fire(() => _bridge.importBackupZip(path, replace: false));

  /// Imports one M3U/M3U8 playlist file.
  Future<bool> importPlaylist(String path) =>
      _fire(() => _bridge.importPlaylistM3u(path));

  /// Merges listening history from [paths].
  Future<bool> importHistory(List<String> paths) =>
      _fire(() => _bridge.importListens(paths));

  /// Writes the listening history to [dest].
  Future<bool> exportHistory(String dest, {required bool csv}) =>
      _fire(() => _bridge.exportListens(dest, csv: csv));

  /// Deletes the whole listening history (the surface confirms first, §8.3).
  Future<bool> clearHistory() => _fire(_bridge.clearListens);

  /// The recorded listen count for the clear confirmation (§8.3), or null when unreadable.
  Future<int?> listensTotal() async {
    try {
      return await _bridge.listensTotal();
    } on Object catch (error) {
      debugPrint('SettingsController.listensTotal failed: $error');
      return null;
    }
  }

  Future<bool> _fire(Future<void> Function() action) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      debugPrint('SettingsController action failed: $error');
      return false;
    }
  }
}

/// The live settings.
final AsyncNotifierProvider<SettingsController, AppSettings>
settingsControllerProvider =
    AsyncNotifierProvider<SettingsController, AppSettings>(
      SettingsController.new,
      name: 'settings',
    );
