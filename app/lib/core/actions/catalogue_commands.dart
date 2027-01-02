/// The catalogue's command layer (WP5.0, UX_SPEC §7).
///
/// Menus never touch the bridge: they call this object, which owns every
/// engine command and the confirmation/Undo snackbar. Undoable edits carry the
/// engine token from `UndoAvailable`; `UndoExpired` dismisses the snackbar. Entries
/// without bridge support stay marked in each catalogue with their GAP id.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/actions/undo_coordinator.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Runs catalogue commands and posts their confirmations.
final class CatalogueCommands {
  CatalogueCommands(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);
  ActionSnackBarService get _snackBar => _ref.read(actionSnackBarProvider);
  UndoCoordinator get _undo => _ref.read(undoCoordinatorProvider);

  Future<void> playAlbum(String albumKey, {int? start, bool shuffle = false}) =>
      _guard(
        () => _bridge.playAlbum(albumKey, start: start, shuffle: shuffle),
        'playAlbum',
      );

  Future<void> playTracks({
    required List<String> trackKeys,
    PlaySourceKind kind = PlaySourceKind.library,
    String? title,
    String? key,
    int? start,
    bool shuffle = false,
  }) => _guard(
    () => _bridge.playTracks(
      trackKeys: trackKeys,
      kind: kind,
      title: title,
      key: key,
      start: start,
      shuffle: shuffle,
    ),
    'playTracks',
  );

  /// Play next, then its confirmation (UX_SPEC §10.4).
  Future<void> playNext(
    List<String> trackKeys, {
    required String confirmation,
  }) async {
    if (await _guard(
      () => _bridge.insertPlayNext(trackKeys),
      'insertPlayNext',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  /// Add to queue, then its confirmation (UX_SPEC §10.4).
  Future<void> addToQueue(
    List<String> trackKeys, {
    required String confirmation,
  }) async {
    if (await _guard(() => _bridge.addToQueue(trackKeys), 'addToQueue')) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  Future<void> insertPlayNextAlbum(
    String albumKey, {
    required String confirmation,
  }) async {
    if (await _guard(
      () => _bridge.insertPlayNextAlbum(albumKey),
      'insertPlayNextAlbum',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  Future<void> addAlbumToQueue(
    String albumKey, {
    required String confirmation,
  }) async {
    if (await _guard(
      () => _bridge.addAlbumToQueue(albumKey),
      'addAlbumToQueue',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  /// Plays a key-based scope (GAP-B1 remainder, WP5.16b): the engine builds the
  /// track list in Rust, so no whole-library list crosses the FFI.
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
    int? start,
    bool? shuffle,
  }) => _guard(
    () => _bridge.playScope(
      scope,
      sort: sort,
      filter: filter,
      start: start,
      shuffle: shuffle,
    ),
    'playScope',
  );

  /// Plays next a key-based scope, then its confirmation (UX_SPEC §10.4).
  Future<void> playNextScope(
    TrackScope scope, {
    required String confirmation,
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) async {
    if (await _guard(
      () => _bridge.playNextScope(scope, sort: sort, filter: filter),
      'playNextScope',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  /// Adds a key-based scope to the queue, then its confirmation.
  Future<void> addScopeToQueue(
    TrackScope scope, {
    required String confirmation,
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) async {
    if (await _guard(
      () => _bridge.addScopeToQueue(scope, sort: sort, filter: filter),
      'addScopeToQueue',
    )) {
      _snackBar.show(SnackMessage(text: confirmation));
    }
  }

  /// Scans one album for ReplayGain and writes its tags (GAP-E7).
  Future<void> scanReplayGainAlbum(String albumKey) => _guard(
    () => _bridge.scanReplayGainAlbum(albumKey),
    'scanReplayGainAlbum',
  );

  /// Sets a user-customized artist picture from a local image (GAP-B3); the file
  /// picker that produces [imagePath] belongs to the overlays (WP5.6).
  Future<void> changeArtistPicture({
    required String artistKey,
    required String imagePath,
  }) => _guard(
    () =>
        _bridge.changeArtistPicture(artistKey: artistKey, imagePath: imagePath),
    'changeArtistPicture',
  );

  /// Removes the customized artist picture (GAP-B3).
  Future<void> resetArtistPicture(String artistKey) =>
      _guard(() => _bridge.resetArtistPicture(artistKey), 'resetArtistPicture');

  /// Re-fetches one artist's picture online (GAP-B3).
  Future<void> refreshArtistPicture({
    required String artistKey,
    String artistName = '',
  }) => _guard(
    () => _bridge.refreshArtistPicture(
      artistKey: artistKey,
      artistName: artistName,
    ),
    'refreshArtistPicture',
  );

  /// Toggles Favorites for [trackKeys] (`Collections::ToggleLikeTracks`, WP5.6).
  Future<void> toggleLikeTracks(List<String> trackKeys) =>
      _guard(() => _bridge.toggleLikeTracks(trackKeys), 'toggleLikeTracks');

  /// Adds [trackKeys] to one playlist (the O3 picker's multi path).
  Future<void> addTracksToPlaylist(int playlistId, List<String> trackKeys) =>
      _guard(
        () => _bridge.addTracksToPlaylist(playlistId, trackKeys),
        'addTracksToPlaylist',
      );

  /// Toggles [trackKeys] in one playlist (the O3 picker's single-track path).
  Future<void> togglePlaylistTracks(int playlistId, List<String> trackKeys) =>
      _guard(
        () => _bridge.togglePlaylistTracks(playlistId, trackKeys),
        'togglePlaylistTracks',
      );

  /// Writes the O5 tag edits into [paths]. Failures arrive as `Tags::Saved`, so this only
  /// reports whether the command was accepted.
  Future<void> saveTags({
    required List<String> paths,
    String? albumKey,
    required TagEditDraft edit,
  }) => _guard(
    () => _bridge.saveTags(paths: paths, albumKey: albumKey, edit: edit),
    'saveTags',
  );

  /// Prunes the missing tracks the user confirmed in O9 (GAP-E5).
  Future<void> pruneMissing(List<String> roots) =>
      _guard(() => _bridge.pruneMissing(roots), 'pruneMissing');

  /// Removes albums after the §8.3 dialog confirmed (no Undo; a rescan adds them back).
  /// False keeps the page where it is instead of navigating away from a failed delete.
  Future<bool> deleteAlbums(List<({String name, String artist})> albums) =>
      _guard(() => _bridge.deleteAlbums(albums), 'deleteAlbums');

  /// Creates a custom playlist (O7).
  Future<void> createPlaylist(String name) =>
      _guard(() => _bridge.createPlaylist(name), 'createPlaylist');

  /// Renames a custom playlist (O7).
  Future<void> renamePlaylist(int id, String name) =>
      _guard(() => _bridge.renamePlaylist(id, name), 'renamePlaylist');

  /// Saves a smart playlist (S7); id 0 creates.
  Future<bool> saveSmartPlaylist(SmartPlaylistData playlist) =>
      _guard(() => _bridge.saveSmartPlaylist(playlist), 'saveSmartPlaylist');

  Future<void> jumpToQueue({
    required QueueSection section,
    required int index,
  }) => _guard(
    () => _bridge.jumpToQueue(section: section, index: index),
    'jumpToQueue',
  );

  /// Moves a queue row. With a [confirmation] the edit registers for Undo
  /// (WP5.4: drag reorder and Alt+↑/↓ are undoable, UX_SPEC §4.6); without
  /// one it is a plain fire-and-forget move.
  Future<void> moveInQueue({
    required QueueSection fromSection,
    required int fromIndex,
    required QueueSection toSection,
    required int toIndex,
    String? confirmation,
    String? undoLabel,
  }) {
    Future<void> move() => _bridge.moveInQueue(
      fromSection: fromSection,
      fromIndex: fromIndex,
      toSection: toSection,
      toIndex: toIndex,
    );
    if (confirmation == null || undoLabel == null) {
      return _guard(move, 'moveInQueue');
    }
    return _undoable(
      UndoKind.moveInQueue,
      confirmation,
      undoLabel,
      move,
      'moveInQueue',
    );
  }

  /// Removes a queue row; Undo appears when the engine arms its slot.
  Future<void> removeFromQueue({
    required QueueSection section,
    required int index,
    required String confirmation,
    required String undoLabel,
  }) => _undoable(
    UndoKind.removeFromQueue,
    confirmation,
    undoLabel,
    () => _bridge.removeFromQueue(section: section, index: index),
    'removeFromQueue',
  );

  /// Clears the queue; Undo appears only if the engine changed something.
  Future<void> clearQueue(
    QueueClearScope scope, {
    required String confirmation,
    required String undoLabel,
  }) => _undoable(
    UndoKind.clearQueue,
    confirmation,
    undoLabel,
    () => _bridge.clearQueue(scope),
    'clearQueue',
  );

  /// Removes one row from a custom playlist with Undo (UX_SPEC §7.1, §10.4).
  ///
  /// The engine has no undo slot for this edit, so [restore] is the UI's inverse: add the
  /// tracks back, then re-apply the shown order.
  Future<bool> removeTrackFromPlaylist({
    required int playlistId,
    required String trackId,
    required String confirmation,
    required String undoLabel,
    required Future<void> Function() restore,
  }) async {
    final bool ok = await _guard(
      () => _bridge.removeTrackFromPlaylist(playlistId, trackId),
      'removeTrackFromPlaylist',
    );
    if (ok) {
      _snackBar.show(
        SnackMessage(
          text: confirmation,
          actionLabel: undoLabel,
          onAction: () => unawaited(restore()),
        ),
      );
    }
    return ok;
  }

  /// Reorders one custom playlist after a drag (UX_SPEC §7.1).
  Future<void> setPlaylistOrder(int playlistId, List<String> trackIds) =>
      _guard(
        () => _bridge.setPlaylistOrder(playlistId, trackIds),
        'setPlaylistOrder',
      );

  /// Reorders Favorites after a drag (UX_SPEC §7.1).
  Future<void> setLikedOrder(List<String> trackIds) =>
      _guard(() => _bridge.setLikedOrder(trackIds), 'setLikedOrder');

  /// Sets a custom playlist's cover (`Collections::SetPlaylistCover`).
  Future<void> setPlaylistCover({
    required int playlistId,
    required String imagePath,
  }) => _guard(
    () =>
        _bridge.setPlaylistCover(playlistId: playlistId, imagePath: imagePath),
    'setPlaylistCover',
  );

  /// Removes a custom playlist's cover (`Collections::RemovePlaylistCover`).
  Future<void> removePlaylistCover(int playlistId) => _guard(
    () => _bridge.removePlaylistCover(playlistId),
    'removePlaylistCover',
  );

  /// Exports one playlist as M3U8 (`Playlists::ExportPlaylistM3u8`).
  /// Returns false when the bridge call fails before reaching the engine.
  Future<bool> exportPlaylistM3u8({
    required PlaylistExportKind kind,
    int? playlistId,
    required String dest,
  }) => _guard(
    () => _bridge.exportPlaylistM3u8(
      kind: kind,
      playlistId: playlistId,
      dest: dest,
    ),
    'exportPlaylistM3u8',
  );

  /// Exports one custom playlist as a ZIP (`Playlists::ExportPlaylistZip`).
  /// Returns false when the bridge call fails before reaching the engine.
  Future<bool> exportPlaylistZip({
    required int playlistId,
    required String dest,
  }) => _guard(
    () => _bridge.exportPlaylistZip(playlistId: playlistId, dest: dest),
    'exportPlaylistZip',
  );

  /// Previews a Spotify / YouTube Music playlist link (GAP-B4).
  Future<RemotePlaylistPreview> previewPlaylistLinkImport(String url) =>
      _bridge.previewPlaylistLinkImport(url);

  /// Creates the playlist a link-import preview matched (GAP-B4). False = the send failed.
  Future<bool> createPlaylistFromLinkImport({
    required String name,
    required List<String> trackIds,
  }) => _guard(
    () => _bridge.createPlaylistFromLinkImport(name: name, trackIds: trackIds),
    'createPlaylistFromLinkImport',
  );

  /// Imports one M3U/M3U8 playlist file. False = the send failed.
  Future<bool> importPlaylistM3u(String path) =>
      _guard(() => _bridge.importPlaylistM3u(path), 'importPlaylistM3u');

  /// Reads a backup / single-playlist ZIP before importing it (GAP-B5).
  Future<ZipArchiveSummary> inspectBackupZip(String path) =>
      _bridge.inspectBackupZip(path);

  /// Imports a backup ZIP; [replace] replaces every collection and must be confirmed first.
  /// False = the send failed.
  Future<bool> importBackupZip(String path, {required bool replace}) => _guard(
    () => _bridge.importBackupZip(path, replace: replace),
    'importBackupZip',
  );

  /// Opens the native image picker for a playlist cover; null means cancelled.
  Future<String?> pickCoverImage() => _bridge.pickCoverImage();

  /// Opens the native import picker for a playlist / backup file; null means cancelled.
  Future<String?> pickPlaylistImportFile() => _bridge.pickPlaylistImportFile();

  /// Opens the native save dialog for a playlist export; null means cancelled.
  ///
  /// [isZip] selects the ZIP filter; the returned path is the portal grant and must not be
  /// rewritten by the caller.
  Future<String?> pickPlaylistExportFile(
    String suggestedName, {
    required bool isZip,
  }) => _bridge.pickPlaylistExportFile(suggestedName, isZip: isZip);

  Future<void> deletePlaylist(
    int id, {
    required bool smart,
    required String confirmation,
    required String undoLabel,
  }) => _undoable(
    UndoKind.deletePlaylist,
    confirmation,
    undoLabel,
    smart
        ? () => _bridge.deleteSmartPlaylist(id)
        : () => _bridge.deletePlaylist(id),
    smart ? 'deleteSmartPlaylist' : 'deletePlaylist',
  );

  /// Registers the confirmation before the send, then drops it if the send
  /// failed before the engine could arm an undo slot.
  Future<void> _undoable(
    UndoKind kind,
    String text,
    String undoLabel,
    Future<void> Function() action,
    String name,
  ) async {
    final PendingUndo pending = _undo.request(
      kind: kind,
      text: text,
      actionLabel: undoLabel,
    );
    if (!await _guard(action, name)) {
      pending.cancel();
    }
  }

  /// Applies the current undo slot; exposed for tests and `Ctrl+Z`.
  Future<void> undo() async {
    final int? token = _ref.read(projectionProvider).undo?.token;
    if (token != null) {
      await _ref.read(projectionProvider.notifier).undo(token);
    }
  }

  Future<bool> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      // A failed command must not crash the UI; WP5.1 turns this into an error
      // snackbar once the engine reports coded errors (GAP-E6).
      debugPrint('CatalogueCommands.$name failed: $error');
      return false;
    }
  }
}

/// The catalogue command runner.
final Provider<CatalogueCommands> catalogueCommandsProvider =
    Provider<CatalogueCommands>(
      CatalogueCommands.new,
      // Engine commands are not idempotent: never retry them behind the user's back.
      retry: (int retryCount, Object error) => null,
      name: 'catalogueCommands',
    );
