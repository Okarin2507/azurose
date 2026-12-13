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

  bool _loadingMore = false;

  /// Called on first read and whenever [libraryGenerationProvider] changes.
  @override
  Future<AlbumsState> build() async {
    // A rescan bumps the generation; `build` then reloads from the first page.
    ref.watch(libraryGenerationProvider);
    final AlbumPage page = await ref
        .read(bridgeProvider)
        .albumsPage(offset: 0, limit: pageSize);
    return AlbumsState(
      albums: page.items,
      total: page.total,
      generation: page.generation,
    );
  }

  /// Appends the next page. No-op while a page is in flight or when everything is loaded.
  Future<void> loadMore() async {
    final AlbumsState? current = state.value;
    if (current == null || !current.hasMore || _loadingMore) {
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
      // the late page; the reloaded provider owns the list now. `isRefreshing` also covers a
      // reload that is still running, and `hasError` a failed one whose old value is kept.
      if (!identical(state.value, current) ||
          state.isRefreshing ||
          state.hasError) {
        return;
      }
      if (page.generation != current.generation) {
        // The library changed while this page was in flight; start over from page one.
        ref.invalidateSelf();
        return;
      }
      state = AsyncValue<AlbumsState>.data(current.appended(page));
    } on Object catch (error, stackTrace) {
      if (ref.mounted) {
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
