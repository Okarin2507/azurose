/// The Tracks tab's state and loading (UX_SPEC §4.2 S2c).
///
/// Pages `tracks_page(TrackScope.all())` in the toolbar's sort and filter; the
/// toolbar's Play/Shuffle never read these rows — they send the same scope and
/// query back to Rust (GAP-B1).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The tracks loaded so far, plus the total the engine reports.
final class TracksState {
  const TracksState({
    required this.tracks,
    required this.total,
    required this.generation,
    this.sort = LibrarySort.nameAsc,
    this.filter = const TrackFilter(),
  });

  final List<TrackRow> tracks;
  final int total;
  final int generation;
  final LibrarySort sort;
  final TrackFilter filter;

  bool get hasMore => tracks.length < total;
  bool get hasActiveQuery => filter.hasActiveQuery;

  TracksState appended(TrackPage page) => TracksState(
    tracks: <TrackRow>[...tracks, ...page.items],
    total: page.total,
    generation: page.generation,
    sort: sort,
    filter: filter,
  );
}

/// Loads the Tracks tab page by page, and reloads when the library changes.
final class TracksController extends AsyncNotifier<TracksState> {
  /// One page is 100 rows, like the album grid's.
  static const int pageSize = 100;

  int _loadedRows = 0;
  bool _loadingMore = false;
  LibrarySort _sort = LibrarySort.nameAsc;
  TrackFilter _filter = const TrackFilter();

  /// The sort the loaded pages use.
  LibrarySort get sort => _sort;

  /// The filter the loaded pages use.
  TrackFilter get filter => _filter;

  /// Applies a new toolbar query and reloads from page one.
  void setQuery({LibrarySort? sort, TrackFilter? filter}) {
    final LibrarySort nextSort = sort ?? _sort;
    final TrackFilter nextFilter = filter ?? _filter;
    if (nextSort == _sort && nextFilter == _filter) {
      return;
    }
    _sort = nextSort;
    _filter = nextFilter;
    _loadedRows = 0;
    ref.invalidateSelf();
  }

  @override
  Future<TracksState> build() async {
    final Ref buildRef = ref;
    final Bridge bridge = ref.read(bridgeProvider);
    final LibrarySort sort = _sort;
    final TrackFilter filter = _filter;
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      // Generation 0 is the pre-load snapshot, not an empty library (I10).
      return TracksState(
        tracks: const <TrackRow>[],
        total: 0,
        generation: 0,
        sort: sort,
        filter: filter,
      );
    }
    final TrackPage page = await bridge.tracksPage(
      scope: const TrackScope.all(),
      sort: sort,
      filter: filter,
      offset: 0,
      limit: pageSize,
    );
    final List<TrackRow> tracks = <TrackRow>[...page.items];
    int total = page.total;
    if (!buildRef.mounted) {
      return TracksState(
        tracks: tracks,
        total: total,
        generation: page.generation,
        sort: sort,
        filter: filter,
      );
    }
    while (tracks.isNotEmpty &&
        tracks.length < _loadedRows &&
        tracks.length < total) {
      final TrackPage next = await bridge.tracksPage(
        scope: const TrackScope.all(),
        sort: sort,
        filter: filter,
        offset: tracks.length,
        limit: pageSize,
      );
      if (!buildRef.mounted) {
        return TracksState(
          tracks: tracks,
          total: total,
          generation: page.generation,
          sort: sort,
          filter: filter,
        );
      }
      tracks.addAll(next.items);
      total = next.total;
      if (next.items.isEmpty) {
        break;
      }
    }
    _loadedRows = tracks.length;
    return TracksState(
      tracks: tracks,
      total: total,
      generation: page.generation,
      sort: sort,
      filter: filter,
    );
  }

  /// Appends the next page. No-op while a page is in flight or all rows loaded.
  Future<void> loadMore() async {
    final TracksState? current = state.value;
    if (current == null ||
        !current.hasMore ||
        _loadingMore ||
        state.isLoading) {
      return;
    }
    _loadingMore = true;
    try {
      final TrackPage page = await ref
          .read(bridgeProvider)
          .tracksPage(
            scope: const TrackScope.all(),
            sort: current.sort,
            filter: current.filter,
            offset: current.tracks.length,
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
      final TracksState next = current.appended(page);
      _loadedRows = next.tracks.length;
      state = AsyncValue<TracksState>.data(next);
    } on Object catch (error, stackTrace) {
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<TracksState>.error(error, stackTrace);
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

/// The Tracks tab.
final AsyncNotifierProvider<TracksController, TracksState> tracksProvider =
    AsyncNotifierProvider<TracksController, TracksState>(
      TracksController.new,
      retry: (int retryCount, Object error) => null,
      name: 'libraryTracks',
    );
