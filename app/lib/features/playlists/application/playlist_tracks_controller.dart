/// The rows of one playlist detail page (S6, UX_SPEC §4.4).
///
/// Paged and owned by Playlists' `application/` layer: the page reads the notifier, never the
/// bridge (§3.8 Dart rule 2). A custom playlist, Favorites and a smart playlist all resolve
/// through the key-based `TrackScope` (GAP-B1), so no track list is built in Dart.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection_providers.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Loads one playlist's tracks, in its stored order.
final class PlaylistTracksController
    extends AsyncNotifier<PlaylistTracksState> {
  PlaylistTracksController(this.playlist);

  /// The detail target the route decoded.
  final PlaylistRef playlist;

  /// One page is the bridge's row cap; longer playlists page further as the list scrolls.
  static const int pageSize = 500;

  /// Rows loaded before a generation reload, restored at the same depth.
  int _loadedRows = 0;

  bool _loadingMore = false;

  @override
  Future<PlaylistTracksState> build() async {
    final Ref buildRef = ref;
    final Bridge bridge = ref.read(bridgeProvider);
    // Reorder, removal and add-to-playlist edits bump the collections
    // generation; reload so the rows follow the stored order.
    ref.watch(collectionsGenerationProvider);
    final int generation = ref.watch(libraryGenerationProvider);
    if (generation == 0) {
      // A deep link can arrive before the engine reads `library.json`; stay empty until the
      // first `Library::Changed` rebuild instead of showing a false empty playlist.
      return const PlaylistTracksState(
        tracks: <TrackRow>[],
        total: 0,
        generation: 0,
      );
    }
    final TrackPage page = await bridge.tracksPage(
      scope: playlist.scope,
      sort: LibrarySort.nameAsc,
      offset: 0,
      limit: pageSize,
    );
    final List<TrackRow> tracks = <TrackRow>[...page.items];
    int total = page.total;
    while (tracks.isNotEmpty &&
        tracks.length < _loadedRows &&
        tracks.length < total) {
      final TrackPage next = await bridge.tracksPage(
        scope: playlist.scope,
        sort: LibrarySort.nameAsc,
        offset: tracks.length,
        limit: pageSize,
      );
      if (!buildRef.mounted) {
        return PlaylistTracksState(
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
    return PlaylistTracksState(
      tracks: tracks,
      total: total,
      generation: page.generation,
    );
  }

  /// Appends the next page; the section calls it near the end of the list.
  Future<void> loadMore() async {
    final PlaylistTracksState? current = state.value;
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
            scope: playlist.scope,
            sort: LibrarySort.nameAsc,
            offset: current.tracks.length,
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
      final PlaylistTracksState next = current.appended(page);
      _loadedRows = next.tracks.length;
      state = AsyncValue<PlaylistTracksState>.data(next);
    } on Object catch (error, stackTrace) {
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<PlaylistTracksState>.error(error, stackTrace);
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

/// The rows of one playlist, keyed by the route's identity.
final playlistTracksProvider =
    AsyncNotifierProvider.autoDispose.family<
      PlaylistTracksController,
      PlaylistTracksState,
      PlaylistRef
    >(
      PlaylistTracksController.new,
      retry: (int retryCount, Object error) => null,
      name: 'playlistTracks',
    );
