/// The flat entry model of the Up next pane (extracted from
/// `queue_entry_tile.dart` for the §3.8 size limit, WP5.3 review round 2):
/// what each list entry is and how the loaded pages flatten into it.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/queue_controller.dart';

/// What a flat pane entry is.
enum QueueEntryKind { nowPlaying, playNextHeader, row, sourceHeader, showMore }

/// One entry of the pane's flat list.
final class QueueFlatEntry {
  const QueueFlatEntry(this.kind, {this.item, this.ref, this.section});

  final QueueEntryKind kind;
  final QueueItem? item;

  /// The playing row's ref (Now playing entries only).
  final QueueRef? ref;

  /// Section a show-more entry loads (show-more entries only).
  final QueueSection? section;
}

/// Builds the pane's flat entry list from the queue state and loaded pages:
/// Now playing, the Play next block, then the source block, each header
/// followed by its loaded upcoming rows and a show-more entry when paged.
List<QueueFlatEntry> buildQueueFlatEntries(
  QueueState queue,
  Track? current,
  QueuePaneState pane,
) {
  final List<QueueFlatEntry> entries = <QueueFlatEntry>[];
  if (current != null) {
    entries.add(
      QueueFlatEntry(QueueEntryKind.nowPlaying, ref: queue.currentRef),
    );
  }
  // The Play next block exists only while it holds upcoming items: with
  // none upcoming (all played, or the only user track is playing) a
  // "Play next · 0" header would be noise (WP5.4 review).
  if (pane.playNextTotal > 0) {
    entries.add(const QueueFlatEntry(QueueEntryKind.playNextHeader));
    for (final QueueItem item in pane.playNextItems) {
      entries.add(QueueFlatEntry(QueueEntryKind.row, item: item));
    }
    if (pane.hasMorePlayNext) {
      entries.add(
        const QueueFlatEntry(
          QueueEntryKind.showMore,
          section: QueueSection.playNext,
        ),
      );
    }
  }
  if (queue.sourceLen > 0) {
    entries.add(const QueueFlatEntry(QueueEntryKind.sourceHeader));
    for (final QueueItem item in pane.sourceItems) {
      entries.add(QueueFlatEntry(QueueEntryKind.row, item: item));
    }
    if (pane.hasMoreSource) {
      entries.add(
        const QueueFlatEntry(
          QueueEntryKind.showMore,
          section: QueueSection.source,
        ),
      );
    }
  }
  return entries;
}
