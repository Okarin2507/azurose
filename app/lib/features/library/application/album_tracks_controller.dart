/// The track list of one album (UX_SPEC §3.1 S3; P4 shows the list and plays from a row).
///
/// Paged and owned by Library's `application/` layer: the page reads the notifier, never the
/// bridge (§3.8 Dart rule 2). The list reloads when the library generation changes, and keeps the
/// stored disc/track order (the bridge sorts an album page with a constant key).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The album's tracks loaded so far, plus the total the engine reports.
final class AlbumTracksState {
  const AlbumTracksState({
    required this.tracks,
    required this.total,
    required this.generation,
  });

  final List<TrackRow> tracks;

  /// Rows in the whole album, before paging.
  final int total;

  /// The library generation the page was computed from.
  final int generation;

  bool get hasMore => tracks.length < total;

  AlbumTracksState appended(TrackPage page) => AlbumTracksState(
    tracks: <TrackRow>[...tracks, ...page.items],
    total: page.total,
    generation: page.generation,
  );
}

/// Loads one album's track list.
final class AlbumTracksController extends AsyncNotifier<AlbumTracksState> {
  AlbumTracksController(this.albumKey);

  /// The opaque album key the route decoded.
  final String albumKey;

  /// One page is the bridge's row cap. Longer albums page further as the list scrolls.
  static const int pageSize = 500;

  /// Rows loaded before a generation reload, restored at the same depth.
  int _loadedRows = 0;

  bool _loadingMore = false;

  @override
  Future<AlbumTracksState> build() async {
    // `ref` always returns the newest Ref: after a rebuild the old build would see a mounted ref
    // and keep fetching. Capture this build's ref so it can notice that it was superseded.
    final Ref buildRef = ref;
    final Bridge bridge = ref.read(bridgeProvider);
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      // A deep link can reach an album before the engine has read `library.json`; generation 0
      // would make every key miss (I10). Stay empty until the `Library::Changed` rebuild.
      return const AlbumTracksState(
        tracks: <TrackRow>[],
        total: 0,
        generation: 0,
      );
    }

    final TrackPage page = await bridge.tracksPage(
      scope: TrackScope.album(albumKey),
      // One album's rows share an `added_at`; the stable sort keeps the stored disc/track order.
      sort: LibrarySort.addedDesc,
      offset: 0,
      limit: pageSize,
    );
    final List<TrackRow> tracks = <TrackRow>[...page.items];
    int total = page.total;
    if (!buildRef.mounted) {
      // A newer generation replaced this build while page one was in flight. The old future is
      // discarded; return its rows without saving a row count the newer build must own.
      return AlbumTracksState(
        tracks: tracks,
        total: total,
        generation: page.generation,
      );
    }
    while (tracks.isNotEmpty &&
        tracks.length < _loadedRows &&
        tracks.length < total) {
      final TrackPage next = await bridge.tracksPage(
        scope: TrackScope.album(albumKey),
        sort: LibrarySort.addedDesc,
        offset: tracks.length,
        limit: pageSize,
      );
      if (!buildRef.mounted) {
        // A generation bump superseded this deep reload. Stop the chain before it fetches another
        // page or overwrites [_loadedRows] with this partial count; the newest build owns both.
        return AlbumTracksState(
          tracks: tracks,
          total: total,
          generation: page.generation,
        );
      }
      tracks.addAll(next.items);
      total = next.total;
      if (next.items.isEmpty) {
        break;
      }
    }
    _loadedRows = tracks.length;
    return AlbumTracksState(
      tracks: tracks,
      total: total,
      generation: page.generation,
    );
  }

  /// Appends the next page; the album page calls it near the end of the list.
  Future<void> loadMore() async {
    final AlbumTracksState? current = state.value;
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
            scope: TrackScope.album(albumKey),
            sort: LibrarySort.addedDesc,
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
      final AlbumTracksState next = current.appended(page);
      _loadedRows = next.tracks.length;
      state = AsyncValue<AlbumTracksState>.data(next);
    } on Object catch (error, stackTrace) {
      // A page that fails after a reload (or retry) must not replace the fresh list with an
      // error: surface the failure only while this exact state is still current and settled.
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<AlbumTracksState>.error(error, stackTrace);
      }
    } finally {
      _loadingMore = false;
    }
  }

  /// Re-reads the list (the error state's "Try again").
  Future<void> refresh() async {
    ref.invalidateSelf();
    await future;
  }
}

/// The tracks of one album, keyed by its opaque key.
final albumTracksProvider =
    AsyncNotifierProvider.autoDispose.family<
      AlbumTracksController,
      AlbumTracksState,
      String
    >(
      AlbumTracksController.new,
      retry: (int retryCount, Object error) => null,
      name: 'albumTracks',
    );
