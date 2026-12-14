/// The full player's header actions (WP5.6): the favorite state and the album/artist keys the
/// catalogue needs.
///
/// The playback `Track` now carries `albumKey` / `artistKey` (additive engine fields), so "Go to
/// album" and "Go to artist" work without a second lookup. The favorite flag comes from the
/// collections read, invalidated by the projection store's collections generation.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Whether one track is in Favorites.
final likedTrackProvider = FutureProvider.family<bool, String>(
  (Ref ref, String trackKey) async {
    ref.watch(
      projectionProvider.select(
        (ProjectionState state) => state.snapshot?.collectionsGeneration ?? 0,
      ),
    );
    final CollectionsSnapshot collections = await ref
        .read(bridgeProvider)
        .collections();
    return collections.liked.contains(trackKey);
  },
  retry: (int retryCount, Object error) => null,
  name: 'likedTrack',
);
