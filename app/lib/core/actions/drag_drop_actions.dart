/// Desktop drag-and-drop commands (WP5.14, UX_SPEC §5.4).
///
/// A [CatalogueDrag] becomes engine commands here, never in a widget (§3.8
/// Dart rule 2): playlists take the tracks (an album resolves through the
/// paged query first), the queue appends or inserts into "Play next", and
/// Favorites toggles only the tracks it does not already hold. Confirmations
/// are the same one-action snackbars the menus use.
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Runs the engine commands behind a desktop drop.
final class DragDropActions {
  DragDropActions(this._ref);

  final Ref _ref;

  /// The bridge's row cap per paged query.
  static const int _pageSize = 500;

  Bridge get _bridge => _ref.read(bridgeProvider);
  ActionSnackBarService get _snackBar => _ref.read(actionSnackBarProvider);

  /// Every track key a payload covers, in player order.
  ///
  /// Albums are paged through `tracksPage` with the album detail's stable
  /// sort, so the dropped order matches the list the user dragged from. A
  /// multi-album selection resolves each album in turn. A bridge failure
  /// returns no keys: a drop must never throw through an `unawaited` handler.
  Future<List<String>> trackKeys(CatalogueDrag drag) async {
    if (drag.albumKeys.isEmpty) {
      return drag.trackKeys;
    }
    final List<String> keys = <String>[];
    try {
      for (final String albumKey in drag.albumKeys) {
        final int start = keys.length;
        while (true) {
          final TrackPage page = await _bridge.tracksPage(
            scope: TrackScope.album(albumKey),
            sort: LibrarySort.addedDesc,
            offset: keys.length - start,
            limit: _pageSize,
          );
          keys.addAll(<String>[for (final TrackRow row in page.items) row.key]);
          if (page.items.isEmpty || keys.length - start >= page.total) {
            break;
          }
        }
      }
      return keys;
    } on Object catch (error) {
      debugPrint('DragDropActions.trackKeys failed: $error');
      return const <String>[];
    }
  }

  /// Adds a payload to one custom playlist.
  Future<bool> addToPlaylist(
    int playlistId,
    CatalogueDrag drag, {
    required String confirmation,
  }) async {
    final List<String> keys = await trackKeys(drag);
    if (keys.isEmpty) {
      return false;
    }
    if (!await _guard(
      () => _bridge.addTracksToPlaylist(playlistId, keys),
      'addTracksToPlaylist',
    )) {
      return false;
    }
    _snackBar.show(SnackMessage(text: confirmation));
    return true;
  }

  /// Adds the payload's not-yet-liked tracks to Favorites.
  ///
  /// The bridge only toggles, so already-liked keys are filtered out: a drop
  /// never removes anything.
  Future<bool> addToFavorites(
    CatalogueDrag drag, {
    required Set<String> liked,
    required String confirmation,
  }) async {
    final List<String> keys = await trackKeys(drag);
    final List<String> fresh = <String>[
      for (final String key in keys)
        if (!liked.contains(key)) key,
    ];
    if (fresh.isEmpty) {
      return false;
    }
    if (!await _guard(
      () => _bridge.toggleLikeTracks(fresh),
      'toggleLikeTracks',
    )) {
      return false;
    }
    _snackBar.show(SnackMessage(text: confirmation));
    return true;
  }

  /// Enqueues a payload in "Play next".
  ///
  /// [playNextIndex] is the absolute drop position inside the user section (a
  /// `QueueRef.index`, or `pane.playNextStart` for its header); null appends.
  /// The engine's add appends at the end of the user section, so the new block
  /// is moved up afterwards (UX_SPEC §5.4).
  ///
  /// When the current track is in the source, the engine first drops the user
  /// rows that already played (`play_next_pos`), so both the append point and
  /// the drop position shift down by `playNextPos`.
  Future<bool> addToQueue(
    CatalogueDrag drag, {
    required QueueState? queue,
    int? playNextIndex,
    required String Function(int count) confirmation,
  }) async {
    final List<String> keys = await trackKeys(drag);
    if (keys.isEmpty) {
      return false;
    }
    if (!await _guard(() => _bridge.addToQueue(keys), 'addToQueue')) {
      return false;
    }
    final int playNextLen = queue?.playNextLen ?? 0;
    // The engine re-anchors the user section behind a playing source track:
    // `insert_user` drains the played prefix and appends to what remains.
    final int playedShift = queue?.currentRef?.section == QueueSection.source
        ? queue!.playNextPos.clamp(0, playNextLen)
        : 0;
    final int appendAt = playNextLen - playedShift;
    final int? insertAt = playNextIndex == null
        ? null
        : (playNextIndex - playedShift).clamp(0, appendAt);
    if (insertAt != null && insertAt < appendAt) {
      // The appended block sits at [appendAt, appendAt + count). Each move
      // starts at the same appended head index plus its offset.
      for (int i = 0; i < keys.length; i++) {
        await _guard(
          () => _bridge.moveInQueue(
            fromSection: QueueSection.playNext,
            fromIndex: appendAt + i,
            toSection: QueueSection.playNext,
            toIndex: insertAt + i,
          ),
          'moveInQueue',
        );
      }
    }
    _snackBar.show(SnackMessage(text: confirmation(keys.length)));
    return true;
  }

  Future<bool> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      // A failed drop must not crash the UI; the row stays where it was.
      debugPrint('DragDropActions.$name failed: $error');
      return false;
    }
  }
}

/// The drag-and-drop command runner.
final Provider<DragDropActions> dragDropActionsProvider =
    Provider<DragDropActions>(
      DragDropActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'dragDropActions',
    );
