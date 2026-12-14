/// Selection state and row gestures for the Up next pane (WP5.4, §4.6).
///
/// Extracted from the tab widget (WP5.4 review): the selection set and
/// its anchor, tap classification (plain jump / Ctrl-toggle /
/// Shift-range), multi-remove, Delete/Alt+arrow keys, and drag-reorder
/// dispatch. Every command still goes through `core/actions`, so Undo
/// behaviour is the catalogue's; this file only interprets gestures.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/drag_drop_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/catalogue_drag.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/queue_drop_target.dart';
import 'package:azurose/features/player/presentation/widgets/queue_flat_entries.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The pane's multi-selection: rows, the range anchor, and the queue
/// revision the selection was made under (a new revision renumbers rows,
/// so a stale selection clears instead of removing the wrong tracks).
final class QueueSelectionState {
  final Set<QueueRef> selection = <QueueRef>{};
  QueueRef? anchor;
  int _revision = -1;

  bool get isEmpty => selection.isEmpty;
  int get length => selection.length;

  void toggle(QueueRef rowRef) {
    if (!selection.remove(rowRef)) {
      selection.add(rowRef);
    }
    anchor = rowRef;
  }

  /// Shift-click range within one section (replaces that section's part
  /// of the selection); cross-section falls back to a plain toggle.
  void selectRange(QueueRef anchorRef, QueueRef target, QueuePaneState pane) {
    if (anchorRef.section != target.section) {
      toggle(target);
      return;
    }
    final List<QueueItem> items = anchorRef.section == QueueSection.playNext
        ? pane.playNextItems
        : pane.sourceItems;
    final int low = anchorRef.index < target.index
        ? anchorRef.index
        : target.index;
    final int high = anchorRef.index < target.index
        ? target.index
        : anchorRef.index;
    selection.removeWhere(
      (QueueRef selected) => selected.section == anchorRef.section,
    );
    for (final QueueItem item in items) {
      if (item.ref.index >= low && item.ref.index <= high) {
        selection.add(item.ref);
      }
    }
  }

  void clear() {
    selection.clear();
    anchor = null;
  }

  /// Drops the selection when [revision] moved on. Returns true when
  /// something was cleared (the caller rebuilds).
  bool syncRevision(int revision) {
    if (revision == _revision) {
      return false;
    }
    _revision = revision;
    if (selection.isEmpty) {
      return false;
    }
    clear();
    return true;
  }
}

/// Classifies a row tap: Ctrl/⌘ toggles selection, Shift extends the
/// anchor's range, anything else jumps (via [jump]).
void queueRowTap({
  required QueueRef rowRef,
  required QueuePaneState pane,
  required QueueSelectionState selection,
  required void Function(QueueRef rowRef) jump,
}) {
  final HardwareKeyboard keyboard = HardwareKeyboard.instance;
  if (keyboard.isControlPressed || keyboard.isMetaPressed) {
    selection.toggle(rowRef);
    return;
  }
  final QueueRef? anchor = selection.anchor;
  if (keyboard.isShiftPressed && anchor != null) {
    selection.selectRange(anchor, rowRef, pane);
    return;
  }
  selection.anchor = rowRef;
  jump(rowRef);
}

/// Removes every selected row, highest index first per section so
/// not-yet-removed indices stay valid. The engine's undo slot is single,
/// so only the last removal's Undo survives (§4.6).
Future<void> removeSelectedQueueRows({
  required WidgetRef ref,
  required QueueSelectionState selection,
  required AppLocalizations l10n,
  required String Function(QueueRef rowRef) titleFor,
  required VoidCallback onCleared,
}) async {
  final List<QueueRef> refs = selection.selection.toList()
    ..sort((QueueRef a, QueueRef b) {
      if (a.section != b.section) {
        return a.section == QueueSection.playNext ? -1 : 1;
      }
      return b.index.compareTo(a.index);
    });
  final Map<QueueRef, String> titles = <QueueRef, String>{
    for (final QueueRef rowRef in refs) rowRef: titleFor(rowRef),
  };
  selection.clear();
  onCleared();
  final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
  for (final QueueRef rowRef in refs) {
    await commands.removeFromQueue(
      section: rowRef.section,
      index: rowRef.index,
      confirmation: l10n.snackRemovedFromQueue(titles[rowRef] ?? ''),
      undoLabel: l10n.snackUndo,
    );
  }
}

/// Delete removes the focused row; Alt+↑/↓ moves it one place within its
/// section's visible range. Other keys are ignored (the row's own
/// handler above us in the focus chain already saw Enter/Space).
KeyEventResult handleQueueRowKey({
  required KeyEvent event,
  required QueueRef rowRef,
  required QueueState queue,
  required QueuePaneState pane,
  required AppLocalizations l10n,
  required WidgetRef ref,
  required String Function(QueueRef rowRef) titleFor,
  required Future<void> Function(QueueRef rowRef, String title) removeRow,
}) {
  if (event is! KeyDownEvent) {
    return KeyEventResult.ignored;
  }
  final bool isCurrent = rowRef == queue.currentRef;
  final LogicalKeyboardKey key = event.logicalKey;
  if (key == LogicalKeyboardKey.delete) {
    if (isCurrent) {
      return KeyEventResult.ignored;
    }
    unawaited(removeRow(rowRef, titleFor(rowRef)));
    return KeyEventResult.handled;
  }
  if (!HardwareKeyboard.instance.isAltPressed || isCurrent) {
    return KeyEventResult.ignored;
  }
  final bool isSource = rowRef.section == QueueSection.source;
  final int start = isSource ? pane.sourceStart : pane.playNextStart;
  final int lastIndex = (isSource ? queue.sourceLen : queue.playNextLen) - 1;
  int? target;
  if (key == LogicalKeyboardKey.arrowUp && rowRef.index > start) {
    target = rowRef.index - 1;
  } else if (key == LogicalKeyboardKey.arrowDown && rowRef.index < lastIndex) {
    target = rowRef.index + 1;
  }
  if (target == null) {
    return KeyEventResult.ignored;
  }
  unawaited(
    ref
        .read(catalogueCommandsProvider)
        .moveInQueue(
          fromSection: rowRef.section,
          fromIndex: rowRef.index,
          toSection: rowRef.section,
          toIndex: target,
          confirmation: l10n.snackMovedInQueue,
          undoLabel: l10n.snackUndo,
        ),
  );
  return KeyEventResult.handled;
}

/// Dispatches a desktop drop onto the pane (WP5.14, UX_SPEC §5.4): the
/// payload joins "Play next" at [playNextIndex] (before that user row), or at
/// the section's end when null. The engine appends and the new block is moved
/// up, so one drop leaves one "Added to queue" snackbar.
Future<void> acceptQueueDrop({
  required WidgetRef ref,
  required QueueState? queue,
  required AppLocalizations l10n,
  required CatalogueDrag drag,
  required int? playNextIndex,
}) => ref
    .read(dragDropActionsProvider)
    .addToQueue(
      drag,
      playNextLen: queue?.playNextLen ?? 0,
      playNextIndex: playNextIndex,
      confirmation: l10n.snackAddedToQueue,
    );

/// Dispatches a drag reorder through the catalogue (undoable).
void handleQueueReorder({
  required WidgetRef ref,
  required AppLocalizations l10n,
  required List<QueueFlatEntry> entries,
  required int oldIndex,
  required int newIndex,
  required QueueState queue,
  required QueuePaneState pane,
}) {
  final QueueFlatEntry dragged = entries[oldIndex];
  final QueueRef? from = dragged.ref ?? dragged.item?.ref;
  if (from == null) {
    return;
  }
  final QueueRef? to = resolveQueueDropTarget(
    entries,
    oldIndex,
    newIndex.clamp(0, entries.length - 1),
    queue,
    pane,
  );
  if (to == null || to == from) {
    return;
  }
  unawaited(
    ref
        .read(catalogueCommandsProvider)
        .moveInQueue(
          fromSection: from.section,
          fromIndex: from.index,
          toSection: to.section,
          toIndex: to.index,
          confirmation: l10n.snackMovedInQueue,
          undoLabel: l10n.snackUndo,
        ),
  );
}
