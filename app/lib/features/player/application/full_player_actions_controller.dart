/// The full player's header actions (WP5.6): the favorite state and the album/artist keys the
/// catalogue needs.
///
/// The playback `Track` now carries `albumKey` / `artistKey` (additive engine fields), so "Go to
/// album" and "Go to artist" work without a second lookup. The favorite flag comes from the
/// collections read, invalidated by the projection store's collections generation.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Cached set of liked track keys, refreshed only when `collectionsGeneration` changes.
final likedTrackKeysProvider = FutureProvider<Set<String>>(
  (Ref ref) async {
    ref.watch(
      projectionProvider.select(
        (ProjectionState state) => state.snapshot?.collectionsGeneration ?? 0,
      ),
    );
    final CollectionsSnapshot collections = await ref
        .read(bridgeProvider)
        .collections();
    return collections.liked.toSet();
  },
  retry: (int retryCount, Object error) => null,
  name: 'likedTrackKeys',
);

/// Whether one track is in Favorites (O(1) lookup, no per-track FFI or family retention).
final likedTrackProvider = Provider.autoDispose
    .family<AsyncValue<bool>, String>(
      (Ref ref, String trackKey) => ref
          .watch(likedTrackKeysProvider)
          .whenData((Set<String> keys) => keys.contains(trackKey)),
      name: 'likedTrack',
    );

/// Saves YouTube Music audio/video quality updates from the full-player overflow menu.
final class FullPlayerQualityActions {
  FullPlayerQualityActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  Future<void> setYtmQuality(YtmQuality quality) => _update(
    (AppSettings current) => current.copyWith(ytmQuality: quality),
    'setYtmQuality',
  );

  Future<void> setYtmVideoMaxHeight(YtmVideoMaxHeight height) => _update(
    (AppSettings current) => current.copyWith(ytmVideoMaxHeight: height),
    'setYtmVideoMaxHeight',
  );

  Future<void> _update(
    AppSettings Function(AppSettings current) transform,
    String name,
  ) async {
    try {
      final AppSettings current = await _bridge.settings();
      await _bridge.saveSettings(transform(current));
    } on Object catch (error) {
      debugPrint('FullPlayerQualityActions.$name failed: $error');
    }
  }
}

/// Commands for switching YouTube Music stream quality from the full player.
final Provider<FullPlayerQualityActions> fullPlayerQualityActionsProvider =
    Provider<FullPlayerQualityActions>(
      FullPlayerQualityActions.new,
      retry: (int retryCount, Object error) => null,
      name: 'fullPlayerQualityActions',
    );
