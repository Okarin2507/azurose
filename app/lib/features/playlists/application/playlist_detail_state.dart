/// Playlist detail state (S6, UX_SPEC §4.4): which playlist a page shows and the rows it loaded.
///
/// Pure values only (§3.8 Dart rule 4): no providers and no bridge calls, so both the routes and
/// the track controller reuse the same identity.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/bridge/bridge.dart';

/// Which of the three playlist kinds a detail page shows.
enum PlaylistDetailKind { liked, custom, smart }

/// One playlist detail target: Favorites, a custom playlist or a smart playlist.
final class PlaylistRef {
  const PlaylistRef.liked() : kind = PlaylistDetailKind.liked, id = null;

  const PlaylistRef.custom(int this.id) : kind = PlaylistDetailKind.custom;

  const PlaylistRef.smart(int this.id) : kind = PlaylistDetailKind.smart;

  final PlaylistDetailKind kind;

  /// The engine id; null for Favorites.
  final int? id;

  /// The key-based scope every play and page call uses (GAP-B1: built in Rust).
  TrackScope get scope => switch (kind) {
    PlaylistDetailKind.liked => const TrackScope.liked(),
    PlaylistDetailKind.custom => TrackScope.playlist(id!),
    PlaylistDetailKind.smart => TrackScope.smartPlaylist(id!),
  };

  /// The catalogue's kind for the shared playlist menu (UX_SPEC §7.1).
  PlaylistKind get catalogueKind => switch (kind) {
    PlaylistDetailKind.liked => PlaylistKind.liked,
    PlaylistDetailKind.custom => PlaylistKind.custom,
    PlaylistDetailKind.smart => PlaylistKind.smart,
  };

  bool get isCustom => kind == PlaylistDetailKind.custom;

  bool get isLiked => kind == PlaylistDetailKind.liked;

  bool get isSmart => kind == PlaylistDetailKind.smart;

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is PlaylistRef && other.kind == kind && other.id == id;

  @override
  int get hashCode => Object.hash(kind, id);
}

/// One playlist's loaded rows plus the totals the header shows.
final class PlaylistTracksState {
  const PlaylistTracksState({
    required this.tracks,
    required this.total,
    required this.generation,
  });

  final List<TrackRow> tracks;

  /// Rows in the whole playlist before paging.
  final int total;

  /// The library generation the page was computed from.
  final int generation;

  bool get hasMore => tracks.length < total;

  /// The stored total duration of the rows loaded so far.
  double get durationS =>
      tracks.fold<double>(0, (double sum, TrackRow row) => sum + row.durationS);

  PlaylistTracksState appended(TrackPage page) => PlaylistTracksState(
    tracks: <TrackRow>[...tracks, ...page.items],
    total: page.total,
    generation: page.generation,
  );
}
