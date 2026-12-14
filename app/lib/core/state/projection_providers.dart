/// Selector providers over the projection store (split out of
/// `projection.dart` for the §3.8 file-size limit, WP5.3 review round 1).
/// `projection.dart` re-exports this file, so existing imports keep
/// working; the store itself (`projectionProvider`,
/// `playbackPositionProvider`) stays there.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The snapshot once the store attached, or null while loading / after a failure.
final Provider<AppSnapshot?> snapshotProvider = Provider<AppSnapshot?>(
  (Ref ref) => ref.watch(projectionProvider).snapshot,
  name: 'snapshot',
);

/// The live playback position in seconds.
///
/// A `ValueNotifier` on purpose: the engine emits ticks up to four times a second, and rebuilding
/// the player bar for each is exactly what §7.3 rule 4 forbids.
final Provider<ValueNotifier<double>> playbackPositionProvider =
    Provider<ValueNotifier<double>>((Ref ref) {
      final ValueNotifier<double> notifier = ValueNotifier<double>(0);
      ref.onDispose(notifier.dispose);
      return notifier;
    }, name: 'playbackPosition');

/// The live undo slot, if any.
final Provider<UndoAvailable?> undoAvailableProvider = Provider<UndoAvailable?>(
  (Ref ref) =>
      ref.watch(projectionProvider.select((ProjectionState s) => s.undo)),
  name: 'undoAvailable',
);

/// The current track's lyrics as last announced, or null while none loaded.
final Provider<LyricsUpdated?> lyricsProvider = Provider<LyricsUpdated?>(
  (Ref ref) =>
      ref.watch(projectionProvider.select((ProjectionState s) => s.lyrics)),
  name: 'lyrics',
);

/// The collections generation; playlist surfaces reload when it changes
/// (search re-runs its query so stale playlist hits drop out, WP5.12
/// round 1).
final Provider<int> collectionsGenerationProvider = Provider<int>(
  (Ref ref) => ref.watch(
    projectionProvider.select(
      (ProjectionState s) => s.snapshot?.collectionsGeneration ?? 0,
    ),
  ),
  name: 'collectionsGeneration',
);

/// The library generation; the album grid reloads when it changes.
final Provider<int> libraryGenerationProvider = Provider<int>(
  (Ref ref) => ref.watch(
    projectionProvider.select(
      (ProjectionState s) => s.snapshot?.libraryMeta.generation ?? 0,
    ),
  ),
  name: 'libraryGeneration',
);
