/// The Up next pane's paged queue (WP5.4, O-15).
///
/// §3.8 Dart rule 2: the pane reads this notifier and never calls the bridge.
/// The engine holds the whole queue; Dart loads the *upcoming* rows of each
/// section (played rows and the playing row itself are not listed — the
/// playing row is the pane's "Now playing" block) one page at a time, and
/// reloads when the queue revision changes. Saving the queue as a playlist
/// pages through both sections in full, current track first (§4.6).
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Where upcoming rows start (absolute indices). Played rows never show:
/// before `playNextPos` in "Play next" (the playing user row is last
/// played); in the source, the engine's `upcomingSourceStart` — deriving
/// it from the cursor alone miscounts once the playing source row is
/// dragged into "Play next" (WP5.4 review finding 2).
({int playNextStart, int sourceStart}) queueVisibleStarts(QueueState queue) {
  final QueueRef? current = queue.currentRef;
  final int playNextStart = current?.section == QueueSection.playNext
      ? current!.index + 1
      : queue.playNextPos;
  return (
    playNextStart: playNextStart.clamp(0, queue.playNextLen),
    sourceStart: queue.upcomingSourceStart.clamp(0, queue.sourceLen),
  );
}

/// The loaded upcoming rows of both sections, plus their totals.
final class QueuePaneState {
  const QueuePaneState({
    required this.playNextItems,
    required this.sourceItems,
    required this.playNextStart,
    required this.sourceStart,
    required this.playNextTotal,
    required this.sourceTotal,
    required this.revision,
  });

  const QueuePaneState.empty()
    : playNextItems = const <QueueItem>[],
      sourceItems = const <QueueItem>[],
      playNextStart = 0,
      sourceStart = 0,
      playNextTotal = 0,
      sourceTotal = 0,
      revision = 0;

  /// Loaded upcoming "Play next" rows, in section order.
  final List<QueueItem> playNextItems;

  /// Loaded upcoming source rows, in section order.
  final List<QueueItem> sourceItems;

  /// Absolute index of the first upcoming row in each section.
  final int playNextStart;
  final int sourceStart;

  /// Upcoming row counts (section length minus the played prefix).
  final int playNextTotal;
  final int sourceTotal;

  /// The queue revision these pages were computed from.
  final int revision;

  bool get hasMorePlayNext => playNextItems.length < playNextTotal;
  bool get hasMoreSource => sourceItems.length < sourceTotal;

  /// Whether any upcoming row is loaded in either section.
  bool get isEmpty => playNextItems.isEmpty && sourceItems.isEmpty;

  QueuePaneState appended(QueueSection section, QueuePage page) =>
      QueuePaneState(
        playNextItems: section == QueueSection.playNext
            ? <QueueItem>[...playNextItems, ...page.items]
            : playNextItems,
        sourceItems: section == QueueSection.source
            ? <QueueItem>[...sourceItems, ...page.items]
            : sourceItems,
        playNextStart: playNextStart,
        sourceStart: sourceStart,
        playNextTotal: section == QueueSection.playNext
            ? page.total - playNextStart
            : playNextTotal,
        sourceTotal: section == QueueSection.source
            ? page.total - sourceStart
            : sourceTotal,
        revision: revision,
      );
}

/// Loads the queue pane's pages and owns the save-as-playlist read.
final class QueueController extends AsyncNotifier<QueuePaneState> {
  /// One page is 100 rows (the albums grid's page, §7.3: cheap and bounded).
  static const int pageSize = 100;

  /// `queue_page` accepts at most 500 rows; the save read uses full pages.
  static const int savePageSize = 500;

  int _loadedPlayNext = 0;
  int _loadedSource = 0;
  bool _loadingMore = false;

  @override
  Future<QueuePaneState> build() async {
    final Ref buildRef = ref;
    final Bridge bridge = ref.read(bridgeProvider);
    final QueueState? queue = ref.watch(
      projectionProvider.select((ProjectionState s) => s.snapshot?.queue),
    );
    if (queue == null) {
      return const QueuePaneState.empty();
    }
    final starts = queueVisibleStarts(queue);
    final (List<QueueItem> playNext, int playNextTotal) = await _fetchSection(
      bridge,
      buildRef,
      QueueSection.playNext,
      starts.playNextStart,
      queue.playNextLen - starts.playNextStart,
      _loadedPlayNext,
    );
    final (List<QueueItem> source, int sourceTotal) = await _fetchSection(
      bridge,
      buildRef,
      QueueSection.source,
      starts.sourceStart,
      queue.sourceLen - starts.sourceStart,
      _loadedSource,
    );
    _loadedPlayNext = playNext.length;
    _loadedSource = source.length;
    return QueuePaneState(
      playNextItems: playNext,
      sourceItems: source,
      playNextStart: starts.playNextStart,
      sourceStart: starts.sourceStart,
      playNextTotal: playNextTotal,
      sourceTotal: sourceTotal,
      revision: queue.revision,
    );
  }

  /// Fetches one section from [start], restoring the previous scroll depth.
  Future<(List<QueueItem>, int)> _fetchSection(
    Bridge bridge,
    Ref buildRef,
    QueueSection section,
    int start,
    int upcomingTotal,
    int previousDepth,
  ) async {
    final List<QueueItem> items = <QueueItem>[];
    int total = upcomingTotal;
    while (items.length < total) {
      final QueuePage page = await bridge.queuePage(
        section: section,
        offset: start + items.length,
        limit: pageSize,
      );
      if (!buildRef.mounted) {
        return (items, page.total - start);
      }
      items.addAll(page.items);
      total = page.total - start;
      // One page beyond the previous depth is enough to prove more remain;
      // a section the user never scrolled loads a single page.
      if (items.length >= pageSize && items.length >= previousDepth) {
        break;
      }
      if (page.items.isEmpty) {
        break;
      }
    }
    return (items, total);
  }

  /// Appends the next page of [section]. No-op while a page is in flight.
  Future<void> loadMore(QueueSection section) async {
    final QueuePaneState? current = state.value;
    if (current == null || _loadingMore || state.isLoading) {
      return;
    }
    final bool hasMore = section == QueueSection.playNext
        ? current.hasMorePlayNext
        : current.hasMoreSource;
    if (!hasMore) {
      return;
    }
    _loadingMore = true;
    try {
      final int start = section == QueueSection.playNext
          ? current.playNextStart
          : current.sourceStart;
      final int loaded = section == QueueSection.playNext
          ? current.playNextItems.length
          : current.sourceItems.length;
      final QueuePage page = await ref
          .read(bridgeProvider)
          .queuePage(section: section, offset: start + loaded, limit: pageSize);
      if (!ref.mounted) {
        return;
      }
      if (!identical(state.value, current) ||
          state.isLoading ||
          state.hasError) {
        return;
      }
      if (page.generation != current.revision) {
        ref.invalidateSelf();
        return;
      }
      final QueuePaneState next = current.appended(section, page);
      _loadedPlayNext = next.playNextItems.length;
      _loadedSource = next.sourceItems.length;
      state = AsyncValue<QueuePaneState>.data(next);
    } on Object catch (error, stackTrace) {
      if (ref.mounted && identical(state.value, current) && !state.isLoading) {
        state = AsyncValue<QueuePaneState>.error(error, stackTrace);
      }
    } finally {
      _loadingMore = false;
    }
  }

  /// Re-reads the first pages (the error state's "Try again").
  void retry() => ref.invalidateSelf();

  /// The whole upcoming queue as track ids, current track first (UX_SPEC
  /// §4.6): played items are excluded, both sections are paged in full.
  Future<List<String>> collectSaveTrackIds() async {
    final AppSnapshot? snapshot = ref.read(snapshotProvider);
    if (snapshot == null) {
      return const <String>[];
    }
    final QueueState queue = snapshot.queue;
    final starts = queueVisibleStarts(queue);
    final List<String> ids = <String>[];
    final String? currentKey = snapshot.playback.current?.key;
    if (currentKey != null) {
      ids.add(currentKey);
    }
    final Bridge bridge = ref.read(bridgeProvider);
    for (final (QueueSection section, int start, int length)
        in <(QueueSection, int, int)>[
          (QueueSection.playNext, starts.playNextStart, queue.playNextLen),
          (QueueSection.source, starts.sourceStart, queue.sourceLen),
        ]) {
      int offset = start;
      while (offset < length) {
        final QueuePage page = await bridge.queuePage(
          section: section,
          offset: offset,
          limit: savePageSize,
        );
        if (page.items.isEmpty) {
          break;
        }
        ids.addAll(page.items.map((QueueItem item) => item.track.key));
        offset += page.items.length;
      }
    }
    return ids;
  }

  /// Saves the queue as a playlist named [name] and shows [confirmation]
  /// (already localised by the caller) on success.
  Future<bool> saveAsPlaylist(String name, String confirmation) async {
    try {
      final List<String> ids = await collectSaveTrackIds();
      if (ids.isEmpty) {
        return false;
      }
      await ref
          .read(bridgeProvider)
          .createPlaylistWithTracks(name: name, trackIds: ids);
    } on Object catch (error) {
      debugPrint('QueueController.saveAsPlaylist failed: $error');
      return false;
    }
    ref.read(actionSnackBarProvider).show(SnackMessage(text: confirmation));
    return true;
  }
}

/// The queue pane's controller.
final AsyncNotifierProvider<QueueController, QueuePaneState> queuePaneProvider =
    AsyncNotifierProvider<QueueController, QueuePaneState>(
      QueueController.new,
      retry: (int retryCount, Object error) => null,
      name: 'queuePane',
    );
