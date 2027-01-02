/// The collections read behind the playlists destination and the O3 picker (WP5.6).
///
/// `collections()` is a small read: favorites' ids, every custom playlist and the smart rule
/// sets. The notifier reloads whenever the projection store's `collectionsGeneration` changes,
/// so a page stays current without its own event parsing.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Loads the collections file and reloads after every engine edit.
final class CollectionsController extends AsyncNotifier<CollectionsSnapshot> {
  @override
  Future<CollectionsSnapshot> build() async {
    ref.watch(
      projectionProvider.select(
        (ProjectionState state) => state.snapshot?.collectionsGeneration ?? 0,
      ),
    );
    return ref.read(bridgeProvider).collections();
  }

  /// Re-reads after a local command when no event has arrived yet.
  Future<void> refresh() async {
    state = const AsyncLoading<CollectionsSnapshot>();
    try {
      state = AsyncData(await ref.read(bridgeProvider).collections());
    } on Object catch (error, stack) {
      state = AsyncError<CollectionsSnapshot>(error, stack);
    }
  }
}

/// The engine's collections file.
final AsyncNotifierProvider<CollectionsController, CollectionsSnapshot>
collectionsProvider =
    AsyncNotifierProvider<CollectionsController, CollectionsSnapshot>(
      CollectionsController.new,
      retry: (int retryCount, Object error) => null,
      name: 'collections',
    );

/// The O3 picker's collection edits, kept out of the widgets (§3.8 Dart rule 2).
final class CollectionsActions {
  CollectionsActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Adds or removes one track (single-track O3 toggle).
  Future<bool> toggleTracks(int playlistId, List<String> trackIds) =>
      _guard(() => _bridge.togglePlaylistTracks(playlistId, trackIds));

  /// Adds every selected track.
  Future<bool> addTracks(int playlistId, List<String> trackIds) =>
      _guard(() => _bridge.addTracksToPlaylist(playlistId, trackIds));

  /// Removes every selected track, one call per track (the engine's API).
  Future<bool> removeTracks(int playlistId, List<String> trackIds) async {
    for (final String trackId in trackIds) {
      if (!await _guard(
        () => _bridge.removeTrackFromPlaylist(playlistId, trackId),
      )) {
        return false;
      }
    }
    return true;
  }

  /// Creates a playlist that already holds [trackIds] (O3 "New playlist…").
  Future<bool> createWithTracks(String name, List<String> trackIds) => _guard(
    () => _bridge.createPlaylistWithTracks(name: name, trackIds: trackIds),
  );

  Future<bool> _guard(Future<void> Function() action) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      debugPrint('CollectionsActions command failed: $error');
      return false;
    }
  }
}

/// The O3 picker's collection edits.
final Provider<CollectionsActions> collectionsActionsProvider =
    Provider<CollectionsActions>(
      CollectionsActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'collectionsActions',
    );
