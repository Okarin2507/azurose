/// The online side of the frb bridge: lyric/cover picker searches, applying a chosen lyric,
/// setting an album cover, artist pictures and the playlist-link import (GAP-B2/B3/B4).
///
/// Kept out of `frb_bridge.dart` like the library queries, so each file stays inside the §3.8
/// size limits; the generated DTOs are mapped here to the app models in `online_models.dart`.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:azurose/src/rust/api/library.dart' as rust_library;
import 'package:azurose/src/rust/api/lyrics.dart' as rust_lyrics;
import 'package:azurose/src/rust/api/playlists.dart' as rust_playlists;

/// The online methods of `FrbBridge`.
mixin FrbOnlineBridge implements Bridge {
  @override
  Future<List<OnlineLyricCandidate>> searchOnlineLyrics({
    required String title,
    String artist = '',
    String album = '',
    double? durationS,
  }) async {
    final List<rust_lyrics.OnlineLyricCandidate> candidates = await rust_lyrics
        .searchOnlineLyrics(
          title: title,
          artist: artist,
          album: album,
          durationS: durationS,
        );
    return candidates
        .map(
          (rust_lyrics.OnlineLyricCandidate c) => OnlineLyricCandidate(
            id: c.id,
            title: c.title,
            artist: c.artist,
            album: c.album,
            durationS: c.durationS,
            text: c.text,
            synced: c.synced,
            instrumental: c.instrumental,
            source: c.source,
            best: c.best,
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<void> applyLyrics({
    required String trackId,
    required String text,
    required LyricsSaveTarget target,
  }) => rust_lyrics.applyLyrics(
    trackId: trackId,
    text: text,
    target: switch (target) {
      LyricsSaveTarget.sidecar => rust_engine.LyricsSaveTarget.sidecar,
      LyricsSaveTarget.cache => rust_engine.LyricsSaveTarget.cache,
    },
  );

  @override
  Future<void> reloadLyrics() => rust_lyrics.reloadLyrics();

  @override
  Future<List<OnlineCoverCandidate>> searchOnlineAlbumCovers({
    required String artist,
    required String album,
  }) async {
    final List<rust_library.OnlineCoverCandidate> candidates =
        await rust_library.searchOnlineAlbumCovers(
          artist: artist,
          album: album,
        );
    return candidates
        .map(
          (rust_library.OnlineCoverCandidate c) => OnlineCoverCandidate(
            title: c.title,
            artist: c.artist,
            year: c.year,
            thumbUrl: c.thumbUrl,
            fullUrls: c.fullUrls,
            source: c.source,
            best: c.best,
          ),
        )
        .toList(growable: false);
  }

  @override
  Future<void> setAlbumCoverFromUrls({
    required String albumKey,
    required List<String> urls,
  }) => rust_library.setAlbumCoverFromUrls(albumKey: albumKey, urls: urls);

  @override
  Future<ArtistPicture?> artistPicture(String artistKey) async {
    final rust_engine.ArtistPictureInfo? info = await rust_library
        .artistPicture(artistKey: artistKey);
    if (info == null) {
      return null;
    }
    return ArtistPicture(
      artistKey: info.artistKey,
      path: info.path,
      custom: info.custom,
    );
  }

  @override
  Future<void> changeArtistPicture({
    required String artistKey,
    required String imagePath,
  }) => rust_library.changeArtistPicture(
    artistKey: artistKey,
    imagePath: imagePath,
  );

  @override
  Future<void> resetArtistPicture(String artistKey) =>
      rust_library.resetArtistPicture(artistKey: artistKey);

  @override
  Future<void> refreshArtistPicture({
    required String artistKey,
    String artistName = '',
  }) => rust_library.refreshArtistPicture(
    artistKey: artistKey,
    artistName: artistName,
  );

  @override
  Future<void> refreshAllArtistPictures() =>
      rust_library.refreshAllArtistPictures();

  @override
  Future<RemotePlaylistPreview> previewPlaylistLinkImport(String url) async {
    final rust_playlists.RemotePlaylistPreview preview = await rust_playlists
        .previewPlaylistLinkImport(url: url);
    return RemotePlaylistPreview(
      source: switch (preview.source) {
        rust_playlists.LinkImportSource.spotify => LinkImportSource.spotify,
        rust_playlists.LinkImportSource.youTubeMusic =>
          LinkImportSource.youTubeMusic,
      },
      name: preview.name,
      matched: preview.matched
          .map(
            (rust_playlists.MatchedRemoteTrack hit) => MatchedRemoteTrack(
              remoteTitle: hit.remoteTitle,
              remoteArtist: hit.remoteArtist,
              localTrackId: hit.localTrackId,
              localTitle: hit.localTitle,
              localArtist: hit.localArtist,
            ),
          )
          .toList(growable: false),
      unmatched: preview.unmatched
          .map(
            (rust_playlists.UnmatchedRemoteTrack track) => UnmatchedRemoteTrack(
              title: track.title,
              artist: track.artist,
              album: track.album,
              durationS: track.durationS,
            ),
          )
          .toList(growable: false),
    );
  }

  @override
  Future<void> createPlaylistFromLinkImport({
    required String name,
    required List<String> trackIds,
  }) => rust_playlists.createPlaylistFromLinkImport(
    name: name,
    trackIds: trackIds,
  );
}
