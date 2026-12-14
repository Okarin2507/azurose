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
    this.swipeToDismiss = false,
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

  /// Compact/Medium rows (fix 11): wrap upcoming rows in a
  /// swipe-to-dismiss `Dismissible` that removes through the same
  /// [onRemoveRow] (catalogue Undo snackbar) as the remove button.
  final bool swipeToDismiss;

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
                    child: Builder(
                      builder: (BuildContext rowContext) => Focus(
                        onKeyEvent: (FocusNode node, KeyEvent event) =>
                            entry.ref == null
                            ? KeyEventResult.ignored
                            : _scopedRowKey(rowContext, event, entry.ref!),
                        child: QueueNowPlayingRow(
                          track: current!,
                          currentRef: entry.ref,
                        ),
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
                // Played count = where the upcoming listing starts. The
                // cursor alone lies once the playing source row is dragged
                // into Play next (boundary re-anchors to 0 while both
                // remaining source rows list as upcoming, round 2).
                queue.upcomingSourceStart.clamp(0, queue.sourceLen),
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
        final Widget rowWidget = KeyedSubtree(
          key: ValueKey<QueueRef>(itemRef),
          child: Builder(
            builder: (BuildContext rowContext) => Focus(
              onKeyEvent: (FocusNode node, KeyEvent event) =>
                  _scopedRowKey(rowContext, event, itemRef),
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
          ),
        );
        if (!swipeToDismiss) {
          return rowWidget;
        }
        // Swipe-to-dismiss (UX_SPEC §4.6 Compact/Medium): dispatch the
        // removal (Undo snackbar via the catalogue) and return false so
        // the row stays until the engine's revision reload drops it —
        // the list is provider-driven, never locally mutated.
        final ColorScheme scheme = Theme.of(context).colorScheme;
        return Dismissible(
          key: ValueKey<QueueRef>(itemRef),
          direction: DismissDirection.endToStart,
          background: Container(
            color: scheme.errorContainer,
            alignment: Alignment.centerRight,
            padding: const EdgeInsets.only(right: 16),
            child: Icon(AzuroseIcons.close, color: scheme.onErrorContainer),
          ),
          confirmDismiss: (DismissDirection direction) async {
            onRemoveRow(itemRef, item.track.title);
            return false;
          },
          child: rowWidget,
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

  /// Row keys (Delete, Alt+↑/↓) apply only while the row itself has
  /// primary focus. Walking up from the primary focus, the first decisive
  /// widget wins: this row's `ListTile` means the keys are the row's;
  /// an `IconButton` (trailing actions), a `MenuItemButton` or the
  /// `MenuAnchor` itself means the keys belong to that control. The open
  /// menu's overlay hangs under its `MenuAnchor` in the element tree, so
  /// any focus inside it — an item, or the menu's own scope right after a
  /// ⋮ click, right-click, Shift+F10 or Menu key — stops at the anchor
  /// before reaching the row's `ListTile` (WP5.4 review rounds 1–3).
  KeyEventResult _scopedRowKey(
    BuildContext rowContext,
    KeyEvent event,
    QueueRef rowRef,
  ) {
    bool sawRow = false;
    Widget? firstDecisive;
    FocusManager.instance.primaryFocus?.context?.visitAncestorElements((
      Element element,
    ) {
      if (identical(element, rowContext)) {
        sawRow = true;
      }
      final Widget widget = element.widget;
      if (firstDecisive == null &&
          (widget is ListTile ||
              widget is IconButton ||
              widget is MenuItemButton ||
              widget is MenuAnchor)) {
        firstDecisive = widget;
      }
      return firstDecisive == null || !sawRow;
    });
    return sawRow && firstDecisive is ListTile
        ? onRowKey(event, rowRef)
        : KeyEventResult.ignored;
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
