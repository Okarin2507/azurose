/// The collections, tag and overlay side of the frb bridge (WP5.6).
///
/// Kept out of `frb_bridge.dart` like the library queries, so each file stays inside the §3.8
/// size limits; the generated DTOs are mapped here to the app models.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:azurose/src/rust/api/library.dart' as rust_library;
import 'package:azurose/src/rust/api/library_overlays.dart' as rust_overlays;
import 'package:azurose/src/rust/api/lyrics.dart' as rust_lyrics;
import 'package:azurose/src/rust/api/playlists.dart' as rust_playlists;
import 'package:azurose/src/rust/api/tags.dart' as rust_tags;

/// The collections / tags / overlay methods of `FrbBridge`.
mixin FrbOverlayBridge implements Bridge {
  @override
  Future<CollectionsSnapshot> collections() async {
    final rust_playlists.CollectionsSnapshotDto dto = await rust_playlists
        .collections();
    return CollectionsSnapshot(
      generation: dto.generation,
      liked: dto.data.liked,
      playlists: dto.data.playlists
          .map(
            (rust_playlists.PlaylistDataDto playlist) => PlaylistData(
              id: playlist.id,
              name: playlist.name,
              trackIds: playlist.trackIds,
              coverArt: playlist.coverArt,
            ),
          )
          .toList(growable: false),
      smart: dto.data.smart
          ?.map(
            (rust_playlists.SmartPlaylistDataDto playlist) => SmartPlaylistData(
              id: playlist.id,
              name: playlist.name,
              matchAll: playlist.matchAll,
              rules: playlist.rules
                  .map(
                    (rust_playlists.SmartRuleDto rule) => SmartRuleData(
                      field: rule.field,
                      op: rule.op,
                      value: rule.value,
                    ),
                  )
                  .toList(growable: false),
              sort: playlist.sort,
              limit: playlist.limit,
            ),
          )
          .toList(growable: false),
    );
  }

  @override
  Future<void> pruneMissing(List<String> roots) =>
      rust_overlays.pruneMissing(roots: roots);

  @override
  Future<void> deleteAlbums(List<({String name, String artist})> albums) =>
      rust_overlays.deleteAlbums(
        albums: <rust_overlays.AlbumRefDto>[
          for (final ({String name, String artist}) album in albums)
            rust_overlays.AlbumRefDto(name: album.name, artist: album.artist),
        ],
      );

  @override
  Future<void> createPlaylist(String name) =>
      rust_playlists.createPlaylist(name: name);

  @override
  Future<void> renamePlaylist(int id, String name) =>
      rust_playlists.renamePlaylist(id: id, name: name);

  @override
  Future<void> addTracksToPlaylist(int playlistId, List<String> trackIds) =>
      rust_playlists.addTracksToPlaylist(
        playlistId: playlistId,
        trackIds: trackIds,
      );

  @override
  Future<void> togglePlaylistTracks(int playlistId, List<String> trackIds) =>
      rust_playlists.togglePlaylistTracks(
        playlistId: playlistId,
        trackIds: trackIds,
      );

  @override
  Future<void> removeTrackFromPlaylist(int playlistId, String trackId) =>
      rust_playlists.removeTrackFromPlaylist(
        playlistId: playlistId,
        trackId: trackId,
      );

  @override
  Future<void> setPlaylistOrder(int playlistId, List<String> trackIds) =>
      rust_playlists.setPlaylistOrder(
        playlistId: playlistId,
        trackIds: trackIds,
      );

  @override
  Future<void> setLikedOrder(List<String> trackIds) =>
      rust_playlists.setLikedOrder(trackIds: trackIds);

  @override
  Future<void> setPlaylistCover({
    required int playlistId,
    required String imagePath,
  }) => rust_playlists.setPlaylistCover(
    playlistId: playlistId,
    imagePath: imagePath,
  );

  @override
  Future<void> removePlaylistCover(int playlistId) =>
      rust_playlists.removePlaylistCover(playlistId: playlistId);

  @override
  Future<void> exportPlaylistM3u8({
    required PlaylistExportKind kind,
    int? playlistId,
    required String dest,
  }) => rust_playlists.exportPlaylistM3U8(
    kind: switch (kind) {
      PlaylistExportKind.liked => rust_playlists.PlaylistExportKind.liked,
      PlaylistExportKind.custom => rust_playlists.PlaylistExportKind.custom,
      PlaylistExportKind.smart => rust_playlists.PlaylistExportKind.smart,
    },
    playlistId: playlistId ?? 0,
    dest: dest,
  );

  @override
  Future<void> exportPlaylistZip({
    required int playlistId,
    required String dest,
  }) => rust_playlists.exportPlaylistZip(playlistId: playlistId, dest: dest);

  @override
  Future<void> toggleLikeTracks(List<String> trackIds) =>
      rust_playlists.toggleLikeTracks(trackIds: trackIds);

  @override
  Future<void> saveSmartPlaylist(SmartPlaylistData playlist) =>
      rust_playlists.saveSmartPlaylist(
        playlist: rust_playlists.SmartPlaylistDataDto(
          id: playlist.id,
          name: playlist.name,
          matchAll: playlist.matchAll,
          rules: playlist.rules
              .map(
                (SmartRuleData rule) => rust_playlists.SmartRuleDto(
                  field: rule.field,
                  op: rule.op,
                  value: rule.value,
                ),
              )
              .toList(growable: false),
          sort: playlist.sort,
          limit: playlist.limit,
        ),
      );

  @override
  Future<void> saveTags({
    required List<String> paths,
    String? albumKey,
    required TagEditDraft edit,
  }) => rust_tags.saveTags(
    paths: paths,
    albumKey: albumKey,
    edit: rust_tags.TagEditDto(
      title: edit.title,
      artist: edit.artist,
      album: edit.album,
      albumArtist: edit.albumArtist,
      year: edit.year,
      track: edit.track,
      disc: edit.disc,
      coverImage: edit.coverImage,
      removeCover: edit.removeCover,
      lyrics: edit.lyrics,
    ),
  );

  @override
  Future<void> setAlbumCoverFromFile({
    required String albumKey,
    required String imagePath,
  }) => rust_library.setAlbumCoverFromFile(
    albumKey: albumKey,
    imagePath: imagePath,
  );

  @override
  Future<void> resetAlbumCover(String albumKey) =>
      rust_library.resetAlbumCover(albumKey: albumKey);

  @override
  Future<int> startLyricsBatch({
    required List<String> targets,
    required LyricsSaveMode saveMode,
    required bool skipExisting,
  }) => rust_lyrics.startLyricsBatch(
    targets: targets,
    saveMode: switch (saveMode) {
      LyricsSaveMode.sidecarLrc => rust_engine.LyricSaveMode.sidecarLrc,
      LyricsSaveMode.embedTag => rust_engine.LyricSaveMode.embedTag,
      LyricsSaveMode.both => rust_engine.LyricSaveMode.both,
    },
    skipExisting: skipExisting,
  );

  @override
  Future<void> cancelLyricsBatch() => rust_lyrics.cancelLyricsBatch();
}
