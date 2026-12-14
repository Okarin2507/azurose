/// S6's commands (UX_SPEC §4.4, §7.1): play, reorder, remove with Undo, rename, cover and export.
///
/// The page calls this object, never the bridge (§3.8 Dart rule 2). Every engine call goes through
/// `CatalogueCommands` so failures and confirmations behave like the rest of the catalogue.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The detail page's command layer.
final class PlaylistDetailActions {
  PlaylistDetailActions(this._ref);

  final Ref _ref;

  CatalogueCommands get _commands => _ref.read(catalogueCommandsProvider);

  /// Plays the whole playlist, from [start] or shuffled.
  Future<void> play(PlaylistRef playlist, {int? start, bool shuffle = false}) =>
      _commands.playScope(playlist.scope, start: start, shuffle: shuffle);

  /// Queues the whole playlist next (UX_SPEC §7.1 play group).
  Future<void> playNext(PlaylistRef playlist, AppLocalizations l10n) =>
      _commands.playNextScope(
        playlist.scope,
        confirmation: l10n.snackPlaysNext(1),
      );

  /// Appends the whole playlist to the queue.
  Future<void> addToQueue(PlaylistRef playlist, AppLocalizations l10n) =>
      _commands.addScopeToQueue(
        playlist.scope,
        confirmation: l10n.snackAddedToQueue(1),
      );

  /// Applies a drag order for a custom playlist or Favorites.
  Future<void> reorder(PlaylistRef playlist, List<String> trackIds) =>
      playlist.isLiked
      ? _commands.setLikedOrder(trackIds)
      : _commands.setPlaylistOrder(playlist.id!, trackIds);

  /// Removes one row; custom playlists offer Undo, Favorites toggles the heart back.
  Future<bool> removeTrack({
    required PlaylistRef playlist,
    required TrackRow track,
    required List<String> shownOrder,
    required String confirmation,
    required String undoLabel,
  }) {
    if (playlist.isLiked) {
      return _commands.toggleLikeTracks(<String>[track.key]).then((_) => true);
    }
    return _commands.removeTrackFromPlaylist(
      playlistId: playlist.id!,
      trackId: track.key,
      confirmation: confirmation,
      undoLabel: undoLabel,
      restore: () => _restoreTrack(
        playlistId: playlist.id!,
        trackId: track.key,
        order: shownOrder,
      ),
    );
  }

  /// Undo for a removal: put the track back, then re-apply the shown order.
  Future<void> _restoreTrack({
    required int playlistId,
    required String trackId,
    required List<String> order,
  }) async {
    await _commands.addTracksToPlaylist(playlistId, <String>[trackId]);
    await _commands.setPlaylistOrder(playlistId, order);
  }

  /// Renames a custom playlist (the F2 dialog).
  Future<void> rename(PlaylistRef playlist, String name) =>
      _commands.renamePlaylist(playlist.id!, name);

  /// Picks an image and sets it as the custom playlist's cover.
  Future<void> changeCover(PlaylistRef playlist) async {
    final String? path = await _commands.pickCoverImage();
    if (path == null) {
      return;
    }
    await _commands.setPlaylistCover(playlistId: playlist.id!, imagePath: path);
  }

  /// Removes the custom playlist's cover.
  Future<void> removeCover(PlaylistRef playlist) =>
      _commands.removePlaylistCover(playlist.id!);

  /// Picks a destination and exports the playlist as M3U8.
  Future<void> exportM3u8(PlaylistRef playlist, String name) async {
    final String? dest = await _commands.pickSavePath('$name.m3u8');
    if (dest == null) {
      return;
    }
    await _commands.exportPlaylistM3u8(
      kind: switch (playlist.kind) {
        PlaylistDetailKind.liked => PlaylistExportKind.liked,
        PlaylistDetailKind.custom => PlaylistExportKind.custom,
        PlaylistDetailKind.smart => PlaylistExportKind.smart,
      },
      playlistId: playlist.id,
      dest: _withExtension(dest, '.m3u8'),
    );
  }

  /// Picks a destination and exports a custom playlist as a ZIP.
  Future<void> exportZip(PlaylistRef playlist, String name) async {
    final String? dest = await _commands.pickSavePath('$name.zip');
    if (dest == null) {
      return;
    }
    await _commands.exportPlaylistZip(
      playlistId: playlist.id!,
      dest: _withExtension(dest, '.zip'),
    );
  }

  /// The save dialog may hand back a path without the extension the engine writes.
  static String _withExtension(String path, String extension) {
    final String lower = path.toLowerCase();
    return lower.endsWith(extension) ? path : '$path$extension';
  }
}

/// The S6 command layer.
final Provider<PlaylistDetailActions> playlistDetailActionsProvider =
    Provider<PlaylistDetailActions>(
      PlaylistDetailActions.new,
      retry: (int retryCount, Object error) => null,
      name: 'playlistDetailActions',
    );

/// Small helper so callers can fire a detail command without awaiting it.
void fire(Future<void> future) => unawaited(future);
