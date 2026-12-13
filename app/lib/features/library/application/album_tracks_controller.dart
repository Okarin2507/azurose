/// The track list of one album (UX_SPEC §3.1 S3; P4 shows the list and plays from a row).
///
/// Paged and owned by Library's `application/` layer: the page reads the notifier, never the
/// bridge (§3.8 Dart rule 2). The list reloads when the library generation changes, and keeps the
/// stored disc/track order (the bridge sorts an album page with a constant key).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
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
}

/// Loads one album's track list.
final class AlbumTracksController extends AsyncNotifier<AlbumTracksState> {
  AlbumTracksController(this.albumKey);

  /// The opaque album key the route decoded.
  final String albumKey;

  /// One album is one small list; the bridge caps a page at 500 rows anyway.
  static const int pageSize = 500;

  @override
  Future<AlbumTracksState> build() async {
    // A rescan bumps the generation; `build` then reloads the list.
    ref.watch(libraryGenerationProvider);
    final TrackPage page = await ref
        .read(bridgeProvider)
        .tracksPage(albumKey: albumKey, offset: 0, limit: pageSize);
    return AlbumTracksState(
      tracks: page.items,
      total: page.total,
      generation: page.generation,
    );
  }

  /// Re-reads the list (the error state's "Try again").
  Future<void> refresh() async {
    ref.invalidateSelf();
    await future;
  }
}

/// The tracks of one album, keyed by its opaque key.
final albumTracksProvider =
    AsyncNotifierProvider.family<
      AlbumTracksController,
      AlbumTracksState,
      String
    >(
      AlbumTracksController.new,
      retry: (int retryCount, Object error) => null,
      name: 'albumTracks',
    );
