/// Which tracks a paged query or a key-based playback call covers.
library;

import 'package:azurose/core/bridge/models/library_models.dart';

/// Which tracks a page or a key-based playback call covers.
enum TrackScopeKind {
  all,
  album,
  artist,
  playlist,
  liked,
  smartPlaylist,
  albums,
  albumKeys,
}

/// A key-based track scope (GAP-B1): the kind plus the opaque key, id or album list it needs.
///
/// Dart sends only this value; the engine builds the `PlayableTrack` list in Rust, so no track
/// list ever crosses the FFI.
final class TrackScope {
  const TrackScope._(
    this.kind, {
    this.key,
    this.id,
    this.sort,
    this.filter,
    this.keys,
  });

  /// The whole library, in the requested sort.
  const TrackScope.all() : this._(TrackScopeKind.all);

  /// One album, from an [AlbumSummary.key] (opaque: send it back unchanged).
  const TrackScope.album(String key) : this._(TrackScopeKind.album, key: key);

  /// One artist, from an [ArtistSummary.key].
  const TrackScope.artist(String key) : this._(TrackScopeKind.artist, key: key);

  /// One custom playlist id.
  const TrackScope.playlist(int id) : this._(TrackScopeKind.playlist, id: id);

  /// The liked/favorites list, in its stored order.
  const TrackScope.liked() : this._(TrackScopeKind.liked);

  /// One smart playlist id.
  const TrackScope.smartPlaylist(int id)
    : this._(TrackScopeKind.smartPlaylist, id: id);

  /// The filtered/sorted album grid the Albums tab currently shows.
  const TrackScope.albums({
    required LibrarySort sort,
    AlbumFilter filter = const AlbumFilter(),
  }) : this._(TrackScopeKind.albums, sort: sort, filter: filter);

  /// An explicit album selection, in the caller's order.
  const TrackScope.albumKeys(List<String> keys)
    : this._(TrackScopeKind.albumKeys, keys: keys);

  final TrackScopeKind kind;
  final String? key;
  final int? id;

  /// `albums`: the album-grid sort.
  final LibrarySort? sort;

  /// `albums`: the album-grid text/chip filter.
  final AlbumFilter? filter;

  /// `albumKeys`: album keys in the caller's order.
  final List<String>? keys;
}
