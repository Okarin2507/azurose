/// One artist's albums and most-played tracks (UX_SPEC §4.3 S4).
///
/// Keyed by the folded `ArtistSummary.key` the route carries. Both reads are
/// single engine pages at the artist scope: the albums page filters by the
/// artist key, the track pages take `TrackScope.artist(key)` in play-count
/// order (the "Most played" list). Playback uses the same scope with natural
/// order (`sort: null`) from the play controller, never these rows.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:azurose/features/library/application/albums_controller.dart';

/// Loads one artist's albums (year descending: newest first), page by page.
final class ArtistAlbumsController extends AsyncNotifier<AlbumsState> {
  ArtistAlbumsController(this.artistKey);

  /// The folded artist key from the route or the master list.
  final String artistKey;

  /// One page is 100 rows, like the album grid's.
  static const int pageSize = 100;

  /// Discography order.
  static const LibrarySort sort = LibrarySort.yearDesc;

  bool _loadingMore = false;

  AlbumFilter get _filter => AlbumFilter(artistKey: artistKey);

  @override
  Future<AlbumsState> build() async {
    final Bridge bridge = ref.read(bridgeProvider);
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      return AlbumsState(
        albums: const <AlbumSummary>[],
        total: 0,
        generation: 0,
        sort: sort,
        filter: _filter,
      );
    }
    final AlbumPage page = await bridge.albumsPage(
      sort: sort,
      filter: _filter,
      offset: 0,
      limit: pageSize,
    );
    return AlbumsState(
      albums: page.items,
      total: page.total,
      generation: page.generation,
      sort: sort,
      filter: _filter,
    );
  }

  /// Re-reads the discography (the error state's "Try again").
  Future<void> refresh() async {
    ref.invalidateSelf();
    await future;
  }

  /// Appends the next discography page.
  Future<void> loadMore() async {
    final AlbumsState? current = state.value;
    if (current == null ||
        !current.hasMore ||
        _loadingMore ||
        state.isLoading) {
      return;
    }
    _loadingMore = true;
    try {
      final AlbumPage page = await ref
          .read(bridgeProvider)
          .albumsPage(
            sort: sort,
            filter: _filter,
            offset: current.albums.length,
            limit: pageSize,
          );
      if (!ref.mounted ||
          !identical(state.value, current) ||
          state.isLoading ||
          state.hasError) {
        return;
      }
      if (page.generation != current.generation) {
        ref.invalidateSelf();
        return;
      }
      state = AsyncValue<AlbumsState>.data(current.appended(page));
    } on Object catch (error, stackTrace) {
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<AlbumsState>.error(error, stackTrace);
      }
    } finally {
      _loadingMore = false;
    }
  }
}

/// One artist's albums, keyed by artist key.
final artistAlbumsProvider =
    AsyncNotifierProvider.autoDispose.family<
      ArtistAlbumsController,
      AlbumsState,
      String
    >(
      ArtistAlbumsController.new,
      retry: (int retryCount, Object error) => null,
      name: 'artistAlbums',
    );

/// One artist's most-played tracks loaded so far, plus the artist's total.
final class ArtistTracksState {
  const ArtistTracksState({
    required this.tracks,
    required this.total,
    required this.generation,
  });

  final List<TrackRow> tracks;

  /// All of the artist's tracks, before the limit.
  final int total;
  final int generation;
}

/// Loads one artist's tracks in play-count order, capped at [limit] rows.
final class ArtistTracksController extends AsyncNotifier<ArtistTracksState> {
  ArtistTracksController(this.artistKey, this.limit);

  final String artistKey;

  /// Rows to load: 5 for "Most played", a page for the expanded list.
  final int limit;

  @override
  Future<ArtistTracksState> build() async {
    final Bridge bridge = ref.read(bridgeProvider);
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      return const ArtistTracksState(
        tracks: <TrackRow>[],
        total: 0,
        generation: 0,
      );
    }
    final TrackPage page = await bridge.tracksPage(
      scope: TrackScope.artist(artistKey),
      sort: LibrarySort.playsDesc,
      offset: 0,
      limit: limit,
    );
    return ArtistTracksState(
      tracks: page.items,
      total: page.total,
      generation: page.generation,
    );
  }

  /// Re-reads the track list (the error state's "Try again").
  Future<void> refresh() async {
    ref.invalidateSelf();
    await future;
  }
}

/// The artist's top tracks (the collapsed "Most played" list of five).
final artistMostPlayedProvider =
    AsyncNotifierProvider.autoDispose.family<
      ArtistTracksController,
      ArtistTracksState,
      String
    >(
      (String key) => ArtistTracksController(key, 5),
      retry: (int retryCount, Object error) => null,
      name: 'artistMostPlayed',
    );

/// The artist's tracks in play-count order (the expanded list, one page).
final artistTracksProvider =
    AsyncNotifierProvider.autoDispose.family<
      ArtistTracksController,
      ArtistTracksState,
      String
    >(
      (String key) => ArtistTracksController(key, 100),
      retry: (int retryCount, Object error) => null,
      name: 'artistTracks',
    );
