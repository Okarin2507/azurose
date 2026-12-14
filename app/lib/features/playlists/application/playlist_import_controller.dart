/// Playlist import commands (UX_SPEC §4.4 header menu, §6.2 group 9, GAP-B4).
///
/// One entry imports an M3U/M3U8 playlist or a backup ZIP (the file decides), and one imports a
/// public Spotify / YouTube Music playlist link. The file work is the bridge's; this object keeps
/// the page's widgets free of engine calls (§3.8 Dart rule 2).
library;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The header menu's import commands.
final class PlaylistImportActions {
  PlaylistImportActions(this._ref);

  final Ref _ref;

  CatalogueCommands get _commands => _ref.read(catalogueCommandsProvider);

  /// Opens the native import picker; null means cancelled.
  Future<String?> pickFile() => _commands.pickPlaylistImportFile();

  /// Reads a ZIP's kind and counts before importing it (GAP-B5).
  Future<ZipArchiveSummary> inspect(String path) =>
      _commands.inspectBackupZip(path);

  /// Imports one M3U/M3U8 playlist file. False = the send failed.
  Future<bool> importM3u(String path) => _commands.importPlaylistM3u(path);

  /// Imports a backup ZIP; [replace] replaces every collection. False = the send failed.
  Future<bool> importZip(String path, {required bool replace}) =>
      _commands.importBackupZip(path, replace: replace);

  /// Fetches a link's tracks and matches them against the library (GAP-B4).
  Future<RemotePlaylistPreview> previewLink(String url) =>
      _commands.previewPlaylistLinkImport(url);

  /// Creates the playlist the preview matched; empty matches create nothing.
  Future<bool> createFromLink({
    required String name,
    required List<String> trackIds,
  }) async {
    if (trackIds.isEmpty) {
      return false;
    }
    return _commands.createPlaylistFromLinkImport(
      name: name,
      trackIds: trackIds,
    );
  }
}

/// The header menu's import commands.
final Provider<PlaylistImportActions> playlistImportActionsProvider =
    Provider<PlaylistImportActions>(
      PlaylistImportActions.new,
      retry: (int retryCount, Object error) => null,
      name: 'playlistImportActions',
    );
