/// The paged artist list's state and loading (UX_SPEC §4.2 S2b).
///
/// Mirrors the album grid's controller: engine pages in, depth restored after
/// a generation reload, a late page never overwrites a fresh list.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The artists loaded so far, plus the total the engine reports.
final class ArtistsState {
  const ArtistsState({
    required this.artists,
    required this.total,
    required this.generation,
    this.sort = LibrarySort.nameAsc,
    this.filter = const ArtistFilter(),
  });

  final List<ArtistSummary> artists;
  final int total;
  final int generation;
  final LibrarySort sort;
  final ArtistFilter filter;

  bool get hasMore => artists.length < total;
  bool get hasActiveQuery => filter.hasActiveQuery;

  ArtistsState appended(ArtistPage page) => ArtistsState(
    artists: <ArtistSummary>[...artists, ...page.items],
    total: page.total,
    generation: page.generation,
    sort: sort,
    filter: filter,
  );
}

/// Loads the artist list page by page, and reloads when the library changes.
final class ArtistsController extends AsyncNotifier<ArtistsState> {
  /// One page is 100 rows, like the album grid's.
  static const int pageSize = 100;

  int _loadedRows = 0;
  bool _loadingMore = false;
  LibrarySort _sort = LibrarySort.nameAsc;
  ArtistFilter _filter = const ArtistFilter();

  /// The sort the loaded pages use.
  LibrarySort get sort => _sort;

  /// The filter the loaded pages use.
  ArtistFilter get filter => _filter;

  /// Applies a new toolbar query and reloads from page one.
  void setQuery({LibrarySort? sort, ArtistFilter? filter}) {
    final LibrarySort nextSort = sort ?? _sort;
    final ArtistFilter nextFilter = filter ?? _filter;
    if (nextSort == _sort && nextFilter == _filter) {
      return;
    }
    _sort = nextSort;
    _filter = nextFilter;
    _loadedRows = 0;
    ref.invalidateSelf();
  }

  @override
  Future<ArtistsState> build() async {
    final Ref buildRef = ref;
    final Bridge bridge = ref.read(bridgeProvider);
    final LibrarySort sort = _sort;
    final ArtistFilter filter = _filter;
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      // Generation 0 is the pre-load snapshot, not an empty library (I10).
      return ArtistsState(
        artists: const <ArtistSummary>[],
        total: 0,
        generation: 0,
        sort: sort,
        filter: filter,
      );
    }
    final ArtistPage page = await bridge.artistsPage(
      sort: sort,
      filter: filter,
      offset: 0,
      limit: pageSize,
    );
    final List<ArtistSummary> artists = <ArtistSummary>[...page.items];
    int total = page.total;
    if (!buildRef.mounted) {
      return ArtistsState(
        artists: artists,
        total: total,
        generation: page.generation,
        sort: sort,
        filter: filter,
      );
    }
    while (artists.isNotEmpty &&
        artists.length < _loadedRows &&
        artists.length < total) {
      final ArtistPage next = await bridge.artistsPage(
        sort: sort,
        filter: filter,
        offset: artists.length,
        limit: pageSize,
      );
      if (!buildRef.mounted) {
        return ArtistsState(
          artists: artists,
          total: total,
          generation: page.generation,
          sort: sort,
          filter: filter,
        );
      }
      artists.addAll(next.items);
      total = next.total;
      if (next.items.isEmpty) {
        break;
      }
    }
    _loadedRows = artists.length;
    return ArtistsState(
      artists: artists,
      total: total,
      generation: page.generation,
      sort: sort,
      filter: filter,
    );
  }

  /// Appends the next page. No-op while a page is in flight or all rows loaded.
  Future<void> loadMore() async {
    final ArtistsState? current = state.value;
    if (current == null ||
        !current.hasMore ||
        _loadingMore ||
        state.isLoading) {
      return;
    }
    _loadingMore = true;
    try {
      final ArtistPage page = await ref
          .read(bridgeProvider)
          .artistsPage(
            sort: current.sort,
            filter: current.filter,
            offset: current.artists.length,
            limit: pageSize,
          );
      if (!ref.mounted) {
        return;
      }
      if (!identical(state.value, current) ||
          state.isLoading ||
          state.hasError) {
        return;
      }
      if (page.generation != current.generation) {
        ref.invalidateSelf();
        return;
      }
      final ArtistsState next = current.appended(page);
      _loadedRows = next.artists.length;
      state = AsyncValue<ArtistsState>.data(next);
    } on Object catch (error, stackTrace) {
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<ArtistsState>.error(error, stackTrace);
      }
    } finally {
      _loadingMore = false;
    }
  }

  /// Re-reads the first page (the error state's "Try again").
  Future<void> refresh() async {
    ref.invalidateSelf();
    await future;
  }
}

/// The artist list.
final AsyncNotifierProvider<ArtistsController, ArtistsState> artistsProvider =
    AsyncNotifierProvider<ArtistsController, ArtistsState>(
      ArtistsController.new,
      retry: (int retryCount, Object error) => null,
      name: 'artists',
    );
