/// The library side of the frb bridge: paged grids, the Tracks filter, key-based playback scopes
/// and the album ReplayGain scan.
///
/// Kept out of `frb_bridge.dart` so each file stays inside the §3.8 size limits; the generated
/// DTOs are mapped here, exactly like the rest of the bridge.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/android_pickers.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_pickers.dart';
import 'package:azurose/src/rust/api/library.dart' as rust;
import 'package:azurose/src/rust/api/player.dart' as rust_player;

/// The library methods of `FrbBridge`.
mixin FrbLibraryQueries implements Bridge {
  @override
  Future<AlbumPage> albumsPage({
    LibrarySort sort = LibrarySort.addedDesc,
    AlbumFilter filter = const AlbumFilter(),
    required int offset,
    required int limit,
  }) async {
    final rust.AlbumPage page = await rust.albumsPage(
      sort: _sort(sort),
      filter: _albumFilter(filter),
      offset: offset,
      limit: limit,
    );
    return AlbumPage(
      items: page.items.map(_albumSummary).toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<ArtistPage> artistsPage({
    LibrarySort sort = LibrarySort.nameAsc,
    ArtistFilter filter = const ArtistFilter(),
    required int offset,
    required int limit,
  }) async {
    final rust.ArtistPage page = await rust.artistsPage(
      sort: _sort(sort),
      filter: _artistFilter(filter),
      offset: offset,
      limit: limit,
    );
    return ArtistPage(
      items: page.items.map(_artistSummary).toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<TrackPage> tracksPage({
    required TrackScope scope,
    LibrarySort sort = LibrarySort.nameAsc,
    TrackFilter filter = const TrackFilter(),
    required int offset,
    required int limit,
  }) async {
    final rust.TrackPage page = await rust.tracksPage(
      scope: _scope(scope),
      sort: _sort(sort),
      filter: _trackFilter(filter),
      offset: offset,
      limit: limit,
    );
    return TrackPage(
      items: page.items.map(_trackRow).toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<SearchResults> search(String query) async {
    final rust.SearchResults results = await rust.search(query: query);
    return SearchResults(
      tracks: results.tracks.map(_trackRow).toList(growable: false),
      albums: results.albums.map(_albumSummary).toList(growable: false),
      artists: results.artists.map(_artistSummary).toList(growable: false),
      playlists: results.playlists.map(_playlistHit).toList(growable: false),
      truncated: SearchTruncation(
        albums: results.truncated.albums,
        artists: results.truncated.artists,
        tracks: results.truncated.tracks,
      ),
    );
  }

  @override
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
    int? start,
    bool? shuffle,
  }) => rust_player.playScope(
    scope: _scope(scope),
    sort: sort == null ? null : _sort(sort),
    filter: _trackFilter(filter),
    start: start,
    shuffle: shuffle,
  );

  @override
  Future<void> playNextScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) => rust_player.insertPlayNextScope(
    scope: _scope(scope),
    sort: sort == null ? null : _sort(sort),
    filter: _trackFilter(filter),
  );

  @override
  Future<void> addScopeToQueue(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
  }) => rust_player.addScopeToQueue(
    scope: _scope(scope),
    sort: sort == null ? null : _sort(sort),
    filter: _trackFilter(filter),
  );

  @override
  Future<void> scanReplayGainAlbum(String albumKey) =>
      rust.scanReplayGainAlbum(albumKey: albumKey);

  @override
  Future<QueuePage> queuePage({
    required QueueSection section,
    required int offset,
    required int limit,
  }) async {
    final rust.QueuePage page = await rust.queuePage(
      section: _queueSection(section),
      offset: offset,
      limit: limit,
    );
    return QueuePage(
      items: page.items
          .map(
            (rust.QueueItemDto item) => QueueItem(
              ref: QueueRef(
                section: _queueSectionFromDto(item.position.section),
                index: item.position.index,
              ),
              track: Track(
                key: item.track.key,
                title: item.track.title,
                artist: item.track.artist,
                album: item.track.album,
                durationS: item.track.durationS,
                codec: item.track.codec,
                sampleRate: item.track.sampleRate,
                bitsPerSample: item.track.bitsPerSample,
                bitrateKbps: item.track.bitrateKbps,
                isLocal: item.track.isLocal,
                albumKey: item.track.albumKey,
                artistKey: item.track.artistKey,
              ),
            ),
          )
          .toList(growable: false),
      offset: page.offset,
      total: page.total,
      generation: page.generation,
    );
  }

  @override
  Future<void> scanFolders(List<String> folders) =>
      rust.scanFolders(folders: folders);

  @override
  Future<List<String>> pickMusicFolders() => switch (HostOs.detect()) {
    HostOs.ios => pickIosFolders(),
    HostOs.android => pickAndroidFolders(),
    _ => rust.pickMusicFolders(),
  };
}

rust_player.QueueSectionDto _queueSection(QueueSection section) =>
    switch (section) {
      QueueSection.playNext => rust_player.QueueSectionDto.playNext,
      QueueSection.source => rust_player.QueueSectionDto.source,
    };

QueueSection _queueSectionFromDto(rust_player.QueueSectionDto section) =>
    switch (section) {
      rust_player.QueueSectionDto.playNext => QueueSection.playNext,
      rust_player.QueueSectionDto.source => QueueSection.source,
    };

rust.LibrarySort _sort(LibrarySort sort) => switch (sort) {
  LibrarySort.addedDesc => rust.LibrarySort.addedDesc,
  LibrarySort.addedAsc => rust.LibrarySort.addedAsc,
  LibrarySort.nameAsc => rust.LibrarySort.nameAsc,
  LibrarySort.nameDesc => rust.LibrarySort.nameDesc,
  LibrarySort.artistAsc => rust.LibrarySort.artistAsc,
  LibrarySort.artistDesc => rust.LibrarySort.artistDesc,
  LibrarySort.yearDesc => rust.LibrarySort.yearDesc,
  LibrarySort.yearAsc => rust.LibrarySort.yearAsc,
  LibrarySort.playedDesc => rust.LibrarySort.playedDesc,
  LibrarySort.playedAsc => rust.LibrarySort.playedAsc,
  LibrarySort.playsDesc => rust.LibrarySort.playsDesc,
  LibrarySort.playsAsc => rust.LibrarySort.playsAsc,
};

String? _text(String? value) {
  final String? trimmed = value?.trim();
  return trimmed == null || trimmed.isEmpty ? null : value;
}

rust.AlbumFilter _albumFilter(AlbumFilter filter) => rust.AlbumFilter(
  artist: filter.artistKey,
  text: _text(filter.text),
  favorites: filter.favorites,
  hiRes: filter.hiRes,
  lossless: filter.lossless,
  dsd: filter.dsd,
  recentlyAdded: filter.recentlyAdded,
);

rust.ArtistFilter _artistFilter(ArtistFilter filter) =>
    rust.ArtistFilter(text: _text(filter.text));

rust.TrackFilter _trackFilter(TrackFilter filter) => rust.TrackFilter(
  text: _text(filter.text),
  favorites: filter.favorites,
  hiRes: filter.hiRes,
  lossless: filter.lossless,
  dsd: filter.dsd,
  recentlyAdded: filter.recentlyAdded,
);

rust.TrackScopeDto _scope(TrackScope scope) => switch (scope.kind) {
  TrackScopeKind.all => const rust.TrackScopeDto(
    kind: rust.TrackScopeKind.all,
    keys: <String>[],
  ),
  TrackScopeKind.album => rust.TrackScopeDto(
    kind: rust.TrackScopeKind.album,
    key: scope.key,
    keys: const <String>[],
  ),
  TrackScopeKind.artist => rust.TrackScopeDto(
    kind: rust.TrackScopeKind.artist,
    key: scope.key,
    keys: const <String>[],
  ),
  TrackScopeKind.playlist => rust.TrackScopeDto(
    kind: rust.TrackScopeKind.playlist,
    id: scope.id,
    keys: const <String>[],
  ),
  TrackScopeKind.liked => const rust.TrackScopeDto(
    kind: rust.TrackScopeKind.liked,
    keys: <String>[],
  ),
  TrackScopeKind.smartPlaylist => rust.TrackScopeDto(
    kind: rust.TrackScopeKind.smartPlaylist,
    id: scope.id,
    keys: const <String>[],
  ),
  TrackScopeKind.albums => rust.TrackScopeDto(
    kind: rust.TrackScopeKind.albums,
    sort: _sort(scope.sort!),
    filter: _albumFilter(scope.filter ?? const AlbumFilter()),
    keys: const <String>[],
  ),
  TrackScopeKind.albumKeys => rust.TrackScopeDto(
    kind: rust.TrackScopeKind.albumKeys,
    keys: scope.keys ?? const <String>[],
  ),
};

AlbumSummary _albumSummary(rust.AlbumSummary album) => AlbumSummary(
  key: album.key,
  name: album.name,
  artist: album.artist,
  year: album.year,
  addedAt: album.addedAt,
  trackCount: album.trackCount,
  durationS: album.durationS,
  quality: (album.quality == null || album.quality!.isEmpty)
      ? null
      : album.quality,
  coverThumbPath: album.coverThumb,
  coverFullPath: album.coverFull,
  artistKey: album.artistKey,
);

ArtistSummary _artistSummary(rust.ArtistSummary artist) => ArtistSummary(
  key: artist.key,
  name: artist.name,
  albumCount: artist.albumCount,
  trackCount: artist.trackCount,
  newestAddedAt: artist.newestAddedAt,
);

PlaylistHit _playlistHit(rust.PlaylistHit playlist) => PlaylistHit(
  id: playlist.id,
  name: playlist.name,
  smart: playlist.smart,
  trackCount: playlist.trackCount,
  coverPath: playlist.coverPath,
);

TrackRow _trackRow(rust.TrackSummary track) => TrackRow(
  key: track.key,
  title: track.title,
  artist: track.artist,
  album: track.album,
  durationS: track.durationS,
  trackNumber: track.trackNumber,
  discNumber: track.discNumber,
  codec: track.codec,
  quality: track.quality,
  sampleRate: track.sampleRate,
  bitsPerSample: track.bitsPerSample,
  channels: track.channels,
  year: track.year,
  addedAt: track.addedAt,
  coverThumbPath: track.coverThumb,
  artistKey: track.artistKey,
);
