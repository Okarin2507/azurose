/// The YouTube Music side of the frb bridge (WP10.2).
///
/// Kept out of `frb_bridge.dart` like the other domain mixins so every file stays inside the §3.8
/// size limits; generated DTOs are mapped here to the models in `bridge_ytm_models.dart`.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/ytm.dart' as rust_ytm;
import 'package:azurose/src/rust/api/ytm/dto.dart' as rust_ytm_dto;

/// The YouTube Music methods of `FrbBridge`.
mixin FrbYtmBridge implements Bridge {
  @override
  Future<bool> ytmCompiled() => rust_ytm.ytmCompiled();

  @override
  Future<void> ytmProbeTools() => rust_ytm.ytmProbeTools();

  @override
  Future<void> ytmImportCookiesFile(String path) =>
      rust_ytm.ytmImportCookiesFile(path: path);

  @override
  Future<void> ytmImportCookiesHeader(String raw) =>
      rust_ytm.ytmImportCookiesHeader(raw: raw);

  @override
  Future<void> ytmImportCookiesBrowser(List<YtmBrowserSource> sources) =>
      rust_ytm.ytmImportCookiesBrowser(
        sources: sources.map(_browserSourceDto).toList(growable: false),
      );

  @override
  Future<void> ytmSignOut() => rust_ytm.ytmSignOut();

  @override
  Future<void> ytmDismissReauthNotice() => rust_ytm.ytmDismissReauthNotice();

  @override
  Future<YtmFeed> ytmHome({String? continuation}) async =>
      _feedFromDto(await rust_ytm.ytmHome(continuation: continuation));

  @override
  Future<YtmFeed> ytmExplore({String? continuation}) async =>
      _feedFromDto(await rust_ytm.ytmExplore(continuation: continuation));

  @override
  Future<YtmLibrary> ytmLibrary() async =>
      _libraryFromDto(await rust_ytm.ytmLibrary());

  @override
  Future<YtmSearchResults> ytmSearch({
    required String query,
    required YtmSearchFilter filter,
    String? continuation,
  }) async => _searchResultsFromDto(
    await rust_ytm.ytmSearch(
      query: query,
      filter: _searchFilter(filter),
      continuation: continuation,
    ),
  );

  @override
  Future<YtmCollectionDetail> ytmAlbumDetail(String browseId) async =>
      _collectionFromDto(await rust_ytm.ytmAlbumDetail(browseId: browseId));

  @override
  Future<YtmCollectionDetail> ytmPlaylistDetail(
    String playlistId, {
    String? continuation,
  }) async => _collectionFromDto(
    await rust_ytm.ytmPlaylistDetail(
      playlistId: playlistId,
      continuation: continuation,
    ),
  );

  @override
  Future<YtmArtistDetail> ytmArtistDetail(String browseId) async =>
      _artistDetailFromDto(await rust_ytm.ytmArtistDetail(browseId: browseId));

  @override
  Future<void> ytmSetLikeStatus({
    required String videoId,
    required bool liked,
  }) => rust_ytm.ytmSetLikeStatus(videoId: videoId, liked: liked);

  @override
  Future<List<YtmBrowserSource>> ytmDetectBrowsers() async =>
      (await rust_ytm.ytmDetectBrowsers())
          .map(_browserSourceFromDto)
          .toList(growable: false);

  @override
  Future<void> ytmOpenInBrowser(String videoId) =>
      rust_ytm.ytmOpenInBrowser(videoId: videoId);

  @override
  Future<void> ytmPlayTracks({
    required List<YtmTrack> tracks,
    required int startIndex,
    required String sourceTitle,
  }) => rust_ytm.ytmPlayTracks(
    tracks: tracks.map(_trackDto).toList(growable: false),
    startIndex: startIndex,
    sourceTitle: sourceTitle,
  );

  @override
  Future<void> ytmPlayNext(YtmTrack track) =>
      rust_ytm.ytmPlayNext(track: _trackDto(track));

  @override
  Future<void> ytmAddToQueue(YtmTrack track) =>
      rust_ytm.ytmAddToQueue(track: _trackDto(track));

  @override
  Future<void> ytmStartRadio(YtmTrack track) =>
      rust_ytm.ytmStartRadio(track: _trackDto(track));

  @override
  Future<void> ytmSetVideoView(bool open) =>
      rust_ytm.ytmSetVideoView(open: open);

  @override
  Future<void> ytmSetVideoActive(bool on) =>
      rust_ytm.ytmSetVideoActive(on_: on);
}

rust_ytm_dto.YtmSearchFilter _searchFilter(YtmSearchFilter filter) =>
    switch (filter) {
      YtmSearchFilter.songs => rust_ytm_dto.YtmSearchFilter.songs,
      YtmSearchFilter.albums => rust_ytm_dto.YtmSearchFilter.albums,
      YtmSearchFilter.artists => rust_ytm_dto.YtmSearchFilter.artists,
      YtmSearchFilter.playlists => rust_ytm_dto.YtmSearchFilter.playlists,
    };

rust_ytm_dto.YtmBrowserSourceDto _browserSourceDto(YtmBrowserSource source) =>
    rust_ytm_dto.YtmBrowserSourceDto(
      id: source.id,
      label: source.label,
      install: source.install,
      profileRoot: source.profileRoot,
    );

YtmBrowserSource _browserSourceFromDto(rust_ytm_dto.YtmBrowserSourceDto dto) =>
    YtmBrowserSource(
      id: dto.id,
      label: dto.label,
      install: dto.install,
      profileRoot: dto.profileRoot,
    );

rust_ytm_dto.YtmTrackDto _trackDto(YtmTrack track) => rust_ytm_dto.YtmTrackDto(
  videoId: track.videoId,
  title: track.title,
  artist: track.artist,
  album: track.album,
  durationS: track.durationS,
  artworkUrl: track.artworkUrl,
  artistBrowseId: track.artistBrowseId,
  albumBrowseId: track.albumBrowseId,
  playlistId: track.playlistId,
);

YtmTrack _trackFromDto(rust_ytm_dto.YtmTrackDto dto) => YtmTrack(
  videoId: dto.videoId,
  title: dto.title,
  artist: dto.artist,
  album: dto.album,
  durationS: dto.durationS,
  artworkUrl: dto.artworkUrl,
  artistBrowseId: dto.artistBrowseId,
  albumBrowseId: dto.albumBrowseId,
  playlistId: dto.playlistId,
);

YtmAlbumCard _albumFromDto(rust_ytm_dto.YtmAlbumCardDto dto) => YtmAlbumCard(
  browseId: dto.browseId,
  title: dto.title,
  artist: dto.artist,
  year: dto.year,
  artworkUrl: dto.artworkUrl,
);

YtmArtistCard _artistCardFromDto(rust_ytm_dto.YtmArtistCardDto dto) =>
    YtmArtistCard(
      browseId: dto.browseId,
      name: dto.name,
      subtitle: dto.subtitle,
      artworkUrl: dto.artworkUrl,
    );

YtmPlaylistCard _playlistCardFromDto(rust_ytm_dto.YtmPlaylistCardDto dto) =>
    YtmPlaylistCard(
      browseId: dto.browseId,
      title: dto.title,
      subtitle: dto.subtitle,
      artworkUrl: dto.artworkUrl,
    );

YtmShelfItem _shelfItemFromDto(rust_ytm_dto.YtmShelfItemDto dto) =>
    YtmShelfItem(
      kind: switch (dto.kind) {
        rust_ytm_dto.YtmShelfItemKind.track => YtmShelfItemKind.track,
        rust_ytm_dto.YtmShelfItemKind.album => YtmShelfItemKind.album,
        rust_ytm_dto.YtmShelfItemKind.artist => YtmShelfItemKind.artist,
        rust_ytm_dto.YtmShelfItemKind.playlist => YtmShelfItemKind.playlist,
      },
      track: dto.track == null ? null : _trackFromDto(dto.track!),
      album: dto.album == null ? null : _albumFromDto(dto.album!),
      artist: dto.artist == null ? null : _artistCardFromDto(dto.artist!),
      playlist: dto.playlist == null
          ? null
          : _playlistCardFromDto(dto.playlist!),
    );

YtmFeed _feedFromDto(rust_ytm_dto.YtmFeedDto dto) => YtmFeed(
  shelves: dto.shelves
      .map(
        (rust_ytm_dto.YtmShelfDto shelf) => YtmShelf(
          title: shelf.title,
          items: shelf.items.map(_shelfItemFromDto).toList(growable: false),
        ),
      )
      .toList(growable: false),
  continuation: dto.continuation,
);

YtmSearchResults _searchResultsFromDto(rust_ytm_dto.YtmSearchResultsDto dto) =>
    YtmSearchResults(
      tracks: dto.tracks.map(_trackFromDto).toList(growable: false),
      albums: dto.albums.map(_albumFromDto).toList(growable: false),
      artists: dto.artists.map(_artistCardFromDto).toList(growable: false),
      playlists: dto.playlists
          .map(_playlistCardFromDto)
          .toList(growable: false),
      continuation: dto.continuation,
    );

YtmCollectionDetail _collectionFromDto(
  rust_ytm_dto.YtmCollectionDetailDto dto,
) => YtmCollectionDetail(
  browseId: dto.browseId,
  title: dto.title,
  subtitle: dto.subtitle,
  description: dto.description,
  thumbnailUrl: dto.thumbnailUrl,
  year: dto.year,
  isAlbum: dto.isAlbum,
  artistBrowseId: dto.artistBrowseId,
  tracks: dto.tracks.map(_trackFromDto).toList(growable: false),
  continuation: dto.continuation,
);

YtmArtistDetail _artistDetailFromDto(rust_ytm_dto.YtmArtistDetailDto dto) =>
    YtmArtistDetail(
      browseId: dto.browseId,
      name: dto.name,
      description: dto.description,
      subscribers: dto.subscribers,
      thumbnailUrl: dto.thumbnailUrl,
      songs: dto.songs.map(_trackFromDto).toList(growable: false),
      albums: dto.albums.map(_albumFromDto).toList(growable: false),
      singles: dto.singles.map(_albumFromDto).toList(growable: false),
    );

YtmLibrary _libraryFromDto(rust_ytm_dto.YtmLibraryDto dto) => YtmLibrary(
  playlists: dto.playlists.map(_playlistCardFromDto).toList(growable: false),
  albums: dto.albums.map(_albumFromDto).toList(growable: false),
  artists: dto.artists.map(_artistCardFromDto).toList(growable: false),
  likedSongs: dto.likedSongs.map(_trackFromDto).toList(growable: false),
  likedContinuation: dto.likedContinuation,
);
