/// The reorderable flat list of the Up next pane (WP5.4, §4.6).
///
/// Owns only the [ReorderableListView] wiring (keys per flat entry);
/// entry rendering is `QueueEntryTile`'s and drop resolution is
/// `resolveQueueDropTarget`'s.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/util/catalogue_drag.dart';
import 'package:azurose/core/util/catalogue_drop_target.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/queue_entry_tile.dart';
import 'package:azurose/features/player/presentation/widgets/queue_flat_entries.dart';
import 'package:material_ui/material_ui.dart';

/// Stable keys for reorderable-list children (one per flat entry).
Key queueEntryKey(QueueFlatEntry entry) => switch (entry.kind) {
  QueueEntryKind.nowPlaying => const ValueKey<String>('now-playing'),
  QueueEntryKind.playNextHeader => const ValueKey<String>('header-play-next'),
  QueueEntryKind.sourceHeader => const ValueKey<String>('header-source'),
  QueueEntryKind.row => ValueKey<QueueRef>(entry.item!.ref),
  QueueEntryKind.showMore => ValueKey<String>(
    'show-more-${entry.section!.name}',
  ),
};

/// Where a desktop drop lands inside the pane (WP5.14, UX_SPEC §5.4).
///
/// A Play next row means "before this row"; its header means "at the top of
/// the **visible** section", i.e. `pane.playNextStart`, so a drop never lands
/// in the already-played prefix. Every other entry (Now playing, the source
/// header, its rows and the show-more button) appends to the user section.
int? externalQueueDropIndex(QueueFlatEntry entry, QueuePaneState pane) =>
    switch (entry.kind) {
      QueueEntryKind.playNextHeader => pane.playNextStart,
      QueueEntryKind.row =>
        entry.item!.ref.section == QueueSection.playNext
            ? entry.item!.ref.index
            : null,
      QueueEntryKind.nowPlaying ||
      QueueEntryKind.sourceHeader ||
      QueueEntryKind.showMore => null,
    };

/// The pane's drag-reorderable list.
class QueueEntriesView extends StatelessWidget {
  const QueueEntriesView({
    this.swipeToDismiss = false,
    required this.entries,
    required this.queue,
    required this.current,
    required this.pane,
    required this.selection,
    required this.scrollController,
    required this.onReorderItem,
    required this.onTapRow,
    required this.onToggleRow,
    required this.onRemoveRow,
    required this.onRowKey,
    required this.onClearPlayNext,
    required this.onShowMore,
    required this.onDropDrag,
    super.key,
  });

  /// Compact rows dismiss by swipe (see `UpNextTab.swipeToDismiss`).
  final bool swipeToDismiss;
  final List<QueueFlatEntry> entries;
  final QueueState queue;
  final Track? current;
  final QueuePaneState pane;
  final Set<QueueRef> selection;
  final ScrollController scrollController;
  final void Function(int oldIndex, int newIndex) onReorderItem;
  final ValueChanged<QueueRef> onTapRow;
  final ValueChanged<QueueRef> onToggleRow;
  final void Function(QueueRef rowRef, String title) onRemoveRow;
  final KeyEventResult Function(KeyEvent event, QueueRef rowRef) onRowKey;
  final VoidCallback onClearPlayNext;
  final ValueChanged<QueueSection> onShowMore;

  /// A desktop drag dropped on an entry (WP5.14): the payload plus the Play
  /// next insertion index, or null to append.
  final void Function(CatalogueDrag drag, int? playNextIndex) onDropDrag;

  @override
  Widget build(BuildContext context) {
    return ReorderableListView(
      scrollController: scrollController,
      buildDefaultDragHandles: false,
      padding: const EdgeInsets.symmetric(vertical: 8),
      onReorderItem: onReorderItem,
      children: <Widget>[
        for (int index = 0; index < entries.length; index++)
          CatalogueDropTarget(
            key: queueEntryKey(entries[index]),
            onAccept: (CatalogueDrag drag) =>
                onDropDrag(drag, externalQueueDropIndex(entries[index], pane)),
            child: QueueEntryTile(
              swipeToDismiss: swipeToDismiss,
              entry: entries[index],
              flatIndex: index,
              queue: queue,
              current: current,
              pane: pane,
              isSelected:
                  entries[index].item != null &&
                  selection.contains(entries[index].item!.ref),
              onTapRow: onTapRow,
              onToggleRow: onToggleRow,
              onRemoveRow: onRemoveRow,
              onRowKey: onRowKey,
              onClearPlayNext: onClearPlayNext,
              onShowMore: onShowMore,
            ),
          ),
      ],
    );
  }
}
