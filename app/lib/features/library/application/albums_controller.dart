/// The paged album grid's state and loading.
///
/// §3.8 Dart rule 2: pages read this notifier and never call the bridge or sort in Dart. The
/// engine pages (`albums_page`) and the notifier only appends pages, so the grid never holds the
/// whole library at once.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The albums loaded so far, plus the total the engine reports.
final class AlbumsState {
  const AlbumsState({
    required this.albums,
    required this.total,
    required this.generation,
  });

  final List<AlbumSummary> albums;

  /// Rows in the whole list, before paging.
  final int total;

  /// The library generation the pages were computed from.
  final int generation;

  bool get hasMore => albums.length < total;

  AlbumsState appended(AlbumPage page) => AlbumsState(
    albums: <AlbumSummary>[...albums, ...page.items],
    total: page.total,
    generation: page.generation,
  );
}

/// Loads the album grid page by page, and reloads when the library generation changes.
final class AlbumsController extends AsyncNotifier<AlbumsState> {
  /// One page is 100 rows: enough for two desktop screens, small enough to stay cheap.
  static const int pageSize = 100;

  /// Rows loaded before the latest reload. A generation bump reloads at least this many, so a
  /// rescan restores the user's scroll depth instead of cutting the list back to page one (I5).
  int _loadedRows = 0;

  bool _loadingMore = false;

  /// Called on first read and whenever [libraryGenerationProvider] changes.
  @override
  Future<AlbumsState> build() async {
    // `ref` always returns the newest Ref: after a rebuild the old build would see a mounted ref
    // and keep fetching. Capture this build's ref so it can notice that it was superseded.
    final Ref buildRef = ref;
    final Bridge bridge = ref.read(bridgeProvider);
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      // The first snapshot may arrive before the engine finished reading `library.json`;
      // generation 0 is an empty feed, not an empty library (I10). Do not query the empty feed:
      // the grid shows its blank state until the `Library::Changed` event rebuilds this provider.
      return const AlbumsState(
        albums: <AlbumSummary>[],
        total: 0,
        generation: 0,
      );
    }

    final AlbumPage page = await bridge.albumsPage(offset: 0, limit: pageSize);
    final List<AlbumSummary> albums = <AlbumSummary>[...page.items];
    int total = page.total;
    if (!buildRef.mounted) {
      // A newer generation replaced this build while page one was in flight. The old future is
      // discarded; return its rows without saving a row count the newer build must own.
      return AlbumsState(
        albums: albums,
        total: total,
        generation: page.generation,
      );
    }
    // Reload the rows that were on screen before the reload, in bridge-sized pages. A rescan of a
    // long scrolled grid must not throw the user back to the top.
    while (albums.isNotEmpty &&
        albums.length < _loadedRows &&
        albums.length < total) {
      final AlbumPage next = await bridge.albumsPage(
        offset: albums.length,
        limit: pageSize,
      );
      if (!buildRef.mounted) {
        // A generation bump superseded this deep reload. Stop the chain before it fetches another
        // page or overwrites [_loadedRows] with this partial count; the newest build owns both.
        return AlbumsState(
          albums: albums,
          total: total,
          generation: page.generation,
        );
      }
      albums.addAll(next.items);
      total = next.total;
      if (next.items.isEmpty) {
        // A page can come back empty only when the feed is being replaced; stop rather than spin.
        break;
      }
    }
    _loadedRows = albums.length;
    return AlbumsState(
      albums: albums,
      total: total,
      generation: page.generation,
    );
  }

  /// Appends the next page. No-op while a page is in flight or when everything is loaded.
  Future<void> loadMore() async {
    final AlbumsState? current = state.value;
    // `isLoading` covers both a manual refresh and a dependency reload: the old value is still
    // visible, but the list is already being replaced, so a page computed against it is stale.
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
          .albumsPage(offset: current.albums.length, limit: pageSize);
      if (!ref.mounted) {
        return;
      }
      // I6: a reload (a generation bump, or the error state's retry) replaced the list while this
      // page was in flight. Appending it would overwrite the fresh state with stale rows, so drop
      // the late page; the reloaded provider owns the list now. `hasError` covers a failed reload
      // whose old value is kept.
      if (!identical(state.value, current) ||
          state.isLoading ||
          state.hasError) {
        return;
      }
      if (page.generation != current.generation) {
        // The library changed while this page was in flight; start over at the same depth.
        ref.invalidateSelf();
        return;
      }
      final AlbumsState next = current.appended(page);
      _loadedRows = next.albums.length;
      state = AsyncValue<AlbumsState>.data(next);
    } on Object catch (error, stackTrace) {
      // A page that fails after a reload (or retry) must not replace the fresh list with an
      // error: surface the failure only while this exact state is still current and settled.
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<AlbumsState>.error(error, stackTrace);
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

/// The album grid.
final AsyncNotifierProvider<AlbumsController, AlbumsState> albumsProvider =
    AsyncNotifierProvider<AlbumsController, AlbumsState>(
      AlbumsController.new,
      retry: (int retryCount, Object error) => null,
      name: 'albums',
    );
