/// One flat entry of the Up next pane's reorderable list (WP5.4, §4.6):
/// the Now playing block, a section header, an upcoming row, or a
/// show-more button — plus the drop-target resolution for drags between
/// them. Rendered by the tab's `ReorderableListView`; all commands route
/// through the callbacks the tab supplies.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/queue_now_playing_row.dart';
import 'package:azurose/features/player/presentation/widgets/queue_row_tile.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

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
  if (queue.playNextLen > 0) {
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

/// Maps a drop position to its engine target ref.
///
/// Rows resolve to their own ref (the engine's `to` is the final index,
/// exactly the adjusted index `onReorderItem` passes). Headers resolve to
/// the section's first upcoming row — its end when none is upcoming, which
/// the engine accepts as append. The Now playing block means "first
/// upcoming in the playing track's section", so a pending row can never be
/// dropped into the played region.
QueueRef? resolveQueueDropTarget(
  QueueFlatEntry target,
  QueueState queue,
  QueuePaneState pane,
) {
  switch (target.kind) {
    case QueueEntryKind.row:
      return target.item!.ref;
    case QueueEntryKind.playNextHeader:
      return QueueRef(
        section: QueueSection.playNext,
        index: pane.playNextStart,
      );
    case QueueEntryKind.sourceHeader:
      return QueueRef(section: QueueSection.source, index: pane.sourceStart);
    case QueueEntryKind.nowPlaying:
      final QueueRef? current = target.ref;
      if (current == null) {
        return null;
      }
      return QueueRef(
        section: current.section,
        index: current.section == QueueSection.playNext
            ? pane.playNextStart
            : pane.sourceStart,
      );
    case QueueEntryKind.showMore:
      final bool isSource = target.section == QueueSection.source;
      final int start = isSource ? pane.sourceStart : pane.playNextStart;
      final int length = isSource ? queue.sourceLen : queue.playNextLen;
      return QueueRef(
        section: target.section!,
        index: length > start ? length - 1 : start,
      );
  }
}

/// Renders one flat pane entry.
class QueueEntryTile extends StatelessWidget {
  const QueueEntryTile({
    required this.entry,
    required this.flatIndex,
    required this.queue,
    required this.current,
    required this.pane,
    required this.isSelected,
    required this.onTapRow,
    required this.onToggleRow,
    required this.onRemoveRow,
    required this.onRowKey,
    required this.onClearPlayNext,
    required this.onShowMore,
    super.key,
  });

  final QueueFlatEntry entry;
  final int flatIndex;
  final QueueState queue;
  final Track? current;
  final QueuePaneState pane;
  final bool isSelected;
  final ValueChanged<QueueRef> onTapRow;
  final ValueChanged<QueueRef> onToggleRow;
  final void Function(QueueRef rowRef, String title) onRemoveRow;
  final KeyEventResult Function(KeyEvent event, QueueRef rowRef) onRowKey;
  final VoidCallback onClearPlayNext;
  final ValueChanged<QueueSection> onShowMore;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    switch (entry.kind) {
      case QueueEntryKind.nowPlaying:
        return KeyedSubtree(
          key: const ValueKey<String>('now-playing'),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 4, 16, 2),
                child: Text(
                  l10n.queueNowPlaying,
                  style: Theme.of(context).textTheme.titleSmall,
                ),
              ),
              Row(
                children: <Widget>[
                  if (entry.ref != null) _dragHandle(flatIndex, l10n),
                  Expanded(
                    child: Focus(
                      onKeyEvent: (FocusNode node, KeyEvent event) =>
                          entry.ref == null
                          ? KeyEventResult.ignored
                          : onRowKey(event, entry.ref!),
                      child: QueueNowPlayingRow(
                        track: current!,
                        currentRef: entry.ref,
                      ),
                    ),
                  ),
                ],
              ),
            ],
          ),
        );
      case QueueEntryKind.playNextHeader:
        final bool currentInPlayNext =
            queue.currentRef?.section == QueueSection.playNext;
        return KeyedSubtree(
          key: const ValueKey<String>('header-play-next'),
          child: _header(
            context,
            l10n.queuePlayNextHeading(pane.playNextTotal),
            trailing: currentInPlayNext
                ? null
                : TextButton(
                    onPressed: onClearPlayNext,
                    child: Text(l10n.queueClearShort),
                  ),
          ),
        );
      case QueueEntryKind.sourceHeader:
        final String heading = queue.sourceTitle == null
            ? l10n.queueNextUpHeading
            : l10n.queueNextFromHeading(
                queue.sourceTitle!,
                queue.sourceCursor ?? queue.currentRef?.index ?? 0,
                queue.sourceLen,
              );
        return KeyedSubtree(
          key: const ValueKey<String>('header-source'),
          child: _header(context, heading),
        );
      case QueueEntryKind.row:
        final QueueItem item = entry.item!;
        final QueueRef itemRef = item.ref;
        final bool isSource = itemRef.section == QueueSection.source;
        final int start = isSource ? pane.sourceStart : pane.playNextStart;
        final int lastIndex =
            (isSource ? queue.sourceLen : queue.playNextLen) - 1;
        return KeyedSubtree(
          key: ValueKey<QueueRef>(itemRef),
          child: Focus(
            onKeyEvent: (FocusNode node, KeyEvent event) =>
                onRowKey(event, itemRef),
            child: Row(
              children: <Widget>[
                _dragHandle(flatIndex, l10n),
                Expanded(
                  child: QueueRowTile(
                    item: item,
                    number: isSource ? itemRef.index + 1 : null,
                    isSelected: isSelected,
                    canMoveUp: itemRef.index > start,
                    canMoveDown: itemRef.index < lastIndex,
                    onTap: () => onTapRow(itemRef),
                    onToggleSelected: () => onToggleRow(itemRef),
                    onRemove: () => onRemoveRow(itemRef, item.track.title),
                  ),
                ),
              ],
            ),
          ),
        );
      case QueueEntryKind.showMore:
        return KeyedSubtree(
          key: ValueKey<String>('show-more-${entry.section!.name}'),
          child: Center(
            child: TextButton(
              onPressed: () => onShowMore(entry.section!),
              child: Text(l10n.queueShowMore),
            ),
          ),
        );
    }
  }

  Widget _header(BuildContext context, String title, {Widget? trailing}) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 8, 2),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Text(title, style: Theme.of(context).textTheme.titleSmall),
          ),
          ?trailing,
        ],
      ),
    );
  }

  Widget _dragHandle(int index, AppLocalizations l10n) {
    // No Tooltip here: its gesture detector wins the arena over the
    // immediate drag recognizer (proven by the widget tests), so the
    // handle carries a Semantics label instead.
    return ReorderableDragStartListener(
      index: index,
      child: Semantics(
        button: true,
        label: l10n.queueDragHandle,
        child: const SizedBox(
          width: 36,
          height: 48,
          child: Icon(AzuroseIcons.menu, size: 20),
        ),
      ),
    );
  }
}
