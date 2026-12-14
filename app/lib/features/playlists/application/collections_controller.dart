/// The collections read behind the playlists destination and the O3 picker (WP5.6).
///
/// `collections()` is a small read: favorites' ids, every custom playlist and the smart rule
/// sets. The notifier reloads whenever the projection store's `collectionsGeneration` changes,
/// so a page stays current without its own event parsing.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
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
