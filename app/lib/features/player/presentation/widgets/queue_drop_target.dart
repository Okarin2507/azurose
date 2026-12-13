/// Drop-target resolution for queue drags (WP5.4 review finding 1).
///
/// Pure gap arithmetic over the pane's flat entries: given the adjusted
/// `onReorderItem` indices, which engine `MoveInQueue` target the drop
/// gap means. Kept out of the widgets so every scenario is unit-testable.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/queue_entry_tile.dart';

/// Maps a reorder to its engine target ref, by the drop **gap**.
///
/// `onReorderItem`'s `newIndex` is already adjusted for the removal, so it
/// is the dragged item's final flat position in the post-removal list.
/// The gap sits between that position's neighbours in the original list:
///
/// - `before`: entry above the gap — `entries[newIndex]` when moving
///   down, else `entries[newIndex - 1]` (null at the top);
/// - `after`: entry below the gap — `entries[newIndex + 1]` when moving
///   down, else `entries[newIndex]` (null at the bottom).
///
/// The gap resolves to a section plus an insertion index in pre-removal
/// coordinates (before a row → its index; after a row → index + 1; a
/// section's end → its length, which the engine accepts as append).
/// Cross-section moves use that index as-is; same-section downward moves
/// subtract 1 (the removal shifts the gap), same-section upward moves
/// keep it. Resolving by the entry *at* `newIndex` instead (the previous
/// behaviour) is off by one in every cross-section case.
QueueRef? resolveQueueDropTarget(
  List<QueueFlatEntry> entries,
  int oldIndex,
  int newIndex,
  QueueState queue,
  QueuePaneState pane,
) {
  final QueueFlatEntry dragged = entries[oldIndex];
  final QueueRef? from = dragged.ref ?? dragged.item?.ref;
  if (from == null) {
    return null;
  }
  final QueueFlatEntry? before = newIndex >= oldIndex
      ? entries[newIndex]
      : (newIndex > 0 ? entries[newIndex - 1] : null);
  final QueueFlatEntry? after = newIndex >= oldIndex
      ? (newIndex + 1 < entries.length ? entries[newIndex + 1] : null)
      : entries[newIndex];
  final (QueueSection, int)? gap = _resolveGap(before, after, queue, pane);
  if (gap == null) {
    return null;
  }
  final (QueueSection dest, int gapIndex) = gap;
  final int toIndex = dest == from.section && newIndex > oldIndex
      ? gapIndex - 1
      : gapIndex;
  final int destLen = dest == QueueSection.playNext
      ? queue.playNextLen
      : queue.sourceLen;
  return QueueRef(section: dest, index: toIndex.clamp(0, destLen));
}

/// The section and pre-removal insertion index of the gap between the
/// entries [before] and [after] it.
(QueueSection, int)? _resolveGap(
  QueueFlatEntry? before,
  QueueFlatEntry? after,
  QueueState queue,
  QueuePaneState pane,
) {
  // A neighbouring row pins the gap inside its section.
  if (after?.kind == QueueEntryKind.row) {
    final QueueRef ref = after!.item!.ref;
    return (ref.section, ref.index);
  }
  if (before?.kind == QueueEntryKind.row) {
    final QueueRef ref = before!.item!.ref;
    return (ref.section, ref.index + 1);
  }
  // Past a show-more entry is the end of its section (append).
  if (before?.kind == QueueEntryKind.showMore) {
    final QueueSection section = before!.section!;
    return (
      section,
      section == QueueSection.playNext ? queue.playNextLen : queue.sourceLen,
    );
  }
  if (after?.kind == QueueEntryKind.showMore) {
    final QueueSection section = after!.section!;
    return (
      section,
      section == QueueSection.playNext ? pane.playNextStart : pane.sourceStart,
    );
  }
  // Headers: the gap above a header belongs to the section before it
  // (its end, when that section has rows — handled above — else its
  // start); the gap below a header is that section's start. The gap
  // above the first header (below Now playing, or the very top) is the
  // first section's start.
  if (after?.kind == QueueEntryKind.playNextHeader) {
    return queue.playNextLen > 0
        ? (QueueSection.playNext, pane.playNextStart)
        : (QueueSection.source, pane.sourceStart);
  }
  if (before?.kind == QueueEntryKind.playNextHeader) {
    return (QueueSection.playNext, pane.playNextStart);
  }
  if (after?.kind == QueueEntryKind.sourceHeader) {
    if (before?.kind == QueueEntryKind.playNextHeader) {
      return (QueueSection.playNext, pane.playNextStart);
    }
    return (QueueSection.source, pane.sourceStart);
  }
  if (before?.kind == QueueEntryKind.sourceHeader) {
    return (QueueSection.source, pane.sourceStart);
  }
  // The gap at the very top, or right below the Now playing block.
  if (after?.kind == QueueEntryKind.nowPlaying ||
      before?.kind == QueueEntryKind.nowPlaying) {
    return queue.playNextLen > 0
        ? (QueueSection.playNext, pane.playNextStart)
        : (QueueSection.source, pane.sourceStart);
  }
  return null;
}
