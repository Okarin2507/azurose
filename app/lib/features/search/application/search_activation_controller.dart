/// Search hit activation (WP5.12, UX_SPEC §7.1, §9.3): plays, queues or
/// plays-next one hit through the catalogue commands, and records the
/// query as a recent search. Split from `search_controller.dart` (the
/// `LibraryPlaybackController` pattern): state lives in the notifier,
/// dispatch lives here.
library;

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Dispatches search activations to the engine via `CatalogueCommands`.
final class SearchActivationController {
  SearchActivationController(this._ref);

  final Ref _ref;

  CatalogueCommands get _commands => _ref.read(catalogueCommandsProvider);

  /// The hit Enter in the field activates: the first visible row (§4.5).
  SearchHitRef? topHit(SearchState state) {
    final List<SearchHitRef> hits = visibleSearchHits(state);
    return hits.isEmpty ? null : hits.first;
  }

  /// Activates the top hit; false when there is nothing to do.
  ///
  /// Round-1 blocker: Enter must never act on an earlier query's hits.
  /// While a newer query is pending (debouncing or in flight) the debounce
  /// is cancelled and the search runs now; the hit is activated only when
  /// the query generation is unchanged across that await and the fresh
  /// answer belongs to the current query. While the search is failed the
  /// top hit is not activated at all.
  Future<bool> activateTopHit(
    SearchState state,
    SearchActivation mode, {
    required SearchConfirmations confirmations,
  }) async {
    if (state.failed) {
      return false;
    }
    SearchState current = state;
    final bool stale =
        current.pending || current.resultsQuery != current.trimmedQuery;
    if (stale && !current.isIdle) {
      final GlobalSearchController notifier = _ref.read(
        searchControllerProvider.notifier,
      );
      final int generation = notifier.queryGeneration;
      await notifier.searchNow();
      if (notifier.queryGeneration != generation) {
        return false;
      }
      current = _ref.read(searchControllerProvider);
      if (current.failed || current.resultsQuery != current.trimmedQuery) {
        return false;
      }
    }
    final SearchHitRef? hit = topHit(current);
    if (hit == null) {
      return false;
    }
    return activate(hit, mode, confirmations: confirmations);
  }

  /// Plays, queues or plays-next one hit (§7.1) and records the query the
  /// hit belongs to as a recent search. A track plays the returned track
  /// list from that track (§4.5 compact / §7.1 entry).
  ///
  /// Explicit row actions run even while the search is failed (round-2
  /// coordinator decision): the visible rows are the user's deliberate
  /// target, and their menus already work. Only the field's Enter
  /// ([activateTopHit]) is guarded while failed.
  Future<bool> activate(
    SearchHitRef hit,
    SearchActivation mode, {
    required SearchConfirmations confirmations,
  }) async {
    final SearchState state = _ref.read(searchControllerProvider);
    final CatalogueCommands commands = _commands;
    _ref
        .read(searchControllerProvider.notifier)
        .recordRecent(state.resultsQuery ?? state.query);
    switch ((hit.kind, mode)) {
      case (SearchHitKind.track, SearchActivation.play):
        await commands.playTracks(
          trackKeys: state.results!.tracks
              .map((TrackRow track) => track.key)
              .toList(),
          kind: PlaySourceKind.search,
          title: (state.resultsQuery ?? state.trimmedQuery).isEmpty
              ? null
              : (state.resultsQuery ?? state.trimmedQuery),
          start: hit.trackIndex ?? 0,
        );
      case (SearchHitKind.track, SearchActivation.queue):
        await commands.addToQueue(<String>[
          hit.track!.key,
        ], confirmation: confirmations.addedToQueue(1));
      case (SearchHitKind.track, SearchActivation.playNext):
        await commands.playNext(<String>[
          hit.track!.key,
        ], confirmation: confirmations.playsNext(1));
      case (SearchHitKind.album, SearchActivation.play):
        await commands.playAlbum(hit.album!.key);
      case (SearchHitKind.album, SearchActivation.queue):
        await commands.addAlbumToQueue(
          hit.album!.key,
          confirmation: confirmations.addedToQueue(hit.album!.trackCount),
        );
      case (SearchHitKind.album, SearchActivation.playNext):
        await commands.insertPlayNextAlbum(
          hit.album!.key,
          confirmation: confirmations.playsNext(hit.album!.trackCount),
        );
      case (SearchHitKind.artist, _):
        final TrackScope scope = TrackScope.artist(hit.artist!.key);
        final int count = hit.artist!.trackCount;
        switch (mode) {
          case SearchActivation.play:
            await commands.playScope(scope);
          case SearchActivation.queue:
            await commands.addScopeToQueue(
              scope,
              confirmation: confirmations.addedToQueue(count),
            );
          case SearchActivation.playNext:
            await commands.playNextScope(
              scope,
              confirmation: confirmations.playsNext(count),
            );
        }
      case (SearchHitKind.playlist, _):
        final PlaylistHit playlist = hit.playlist!;
        final TrackScope scope = playlist.smart
            ? TrackScope.smartPlaylist(playlist.id)
            : TrackScope.playlist(playlist.id);
        // A smart hit carries no count; the =1 wording names no number.
        final int count = playlist.trackCount ?? 1;
        switch (mode) {
          case SearchActivation.play:
            await commands.playScope(scope);
          case SearchActivation.queue:
            await commands.addScopeToQueue(
              scope,
              confirmation: confirmations.addedToQueue(count),
            );
          case SearchActivation.playNext:
            await commands.playNextScope(
              scope,
              confirmation: confirmations.playsNext(count),
            );
        }
    }
    return true;
  }
}

/// The search activation dispatch.
final Provider<SearchActivationController> searchActivationProvider =
    Provider<SearchActivationController>(
      SearchActivationController.new,
      // Engine commands are not idempotent: never retry them (§3.8).
      retry: (int retryCount, Object error) => null,
      name: 'searchActivation',
    );
