/// The "Up next" tab of the supporting pane (WP5.4, UX_SPEC §4.6 S9).
///
/// Three blocks in one [ReorderableListView]: Now playing, "Play next"
/// (the user section, O-15) and "Next from {source}", so rows drag within
/// and across sections through the engine's `MoveInQueue` (GAP-E2) and
/// every edit goes through `core/actions` — remove, clear and move land
/// on the single-slot Undo snackbar (§10.4). Multi-select is desktop
/// Ctrl/⌘-click (Shift-click ranges within a section); Delete removes
/// the focused row, Alt+↑/↓ moves it. Pages come from
/// `queuePaneProvider`; this widget owns selection and gestures only.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/util/format.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/sections/queue_overflow_section.dart';
import 'package:azurose/features/player/presentation/sections/queue_selection_section.dart';
import 'package:azurose/features/player/presentation/widgets/queue_entry_tile.dart';
import 'package:azurose/features/player/presentation/widgets/save_queue_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The queue tab: Now playing, Play next, Next from {source}.
class UpNextTab extends ConsumerStatefulWidget {
  const UpNextTab({super.key});

  @override
  ConsumerState<UpNextTab> createState() => _UpNextTabState();
}

class _UpNextTabState extends ConsumerState<UpNextTab> {
  final ScrollController _scrollController = ScrollController();
  final Set<QueueRef> _selection = <QueueRef>{};
  QueueRef? _anchor;
  int _selectionRevision = -1;

  @override
  void dispose() {
    _scrollController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<QueuePaneState> async = ref.watch(queuePaneProvider);
    final (QueueState? queue, Track? current) = ref.watch(
      projectionProvider.select(
        (ProjectionState s) =>
            (s.snapshot?.queue, s.snapshot?.playback.current),
      ),
    );
    // A new revision renumbers rows; a stale selection would remove the
    // wrong tracks, so it clears with the reload.
    ref.listen<AsyncValue<QueuePaneState>>(queuePaneProvider, (_, next) {
      final int? revision = next.value?.revision;
      if (revision != null && revision != _selectionRevision) {
        _selectionRevision = revision;
        if (_selection.isNotEmpty) {
          setState(() {
            _selection.clear();
            _anchor = null;
          });
        }
      }
    });
    final QueuePaneState? pane = async.value;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (_selection.isEmpty)
          QueueOverflowSection(
            queue: queue,
            pane: pane,
            onSave: () => unawaited(_saveFlow(l10n)),
            onGoToCurrent: _goToCurrent,
          )
        else
          QueueSelectionSection(
            selectedCount: _selection.length,
            onRemoveSelected: () => unawaited(_removeSelected(l10n)),
            onClearSelection: () => setState(() {
              _selection.clear();
              _anchor = null;
            }),
          ),
        Expanded(
          child: async.hasError && pane == null
              ? StateMessage(
                  icon: AzuroseIcons.queueMusic,
                  title: l10n.queueLoadError,
                  actionLabel: l10n.libraryRetry,
                  onAction: () => ref.read(queuePaneProvider.notifier).retry(),
                )
              : pane == null
              ? const _LoadingBar()
              : queue == null || (current == null && pane.isEmpty)
              ? StateMessage(
                  icon: AzuroseIcons.queueMusic,
                  title: l10n.queueEmptyTitle,
                  actionLabel: l10n.queueEmptyAction,
                  onAction: () => context.go(LibraryRoutes.library),
                )
              : _buildList(l10n, queue, current, pane),
        ),
        if (pane != null && (current != null || !pane.isEmpty))
          _footer(l10n, queue, current, pane),
      ],
    );
  }

  Widget _buildList(
    AppLocalizations l10n,
    QueueState queue,
    Track? current,
    QueuePaneState pane,
  ) {
    final List<QueueFlatEntry> entries = buildQueueFlatEntries(
      queue,
      current,
      pane,
    );
    return ReorderableListView(
      scrollController: _scrollController,
      buildDefaultDragHandles: false,
      padding: const EdgeInsets.symmetric(vertical: 8),
      onReorderItem: (int oldIndex, int newIndex) =>
          _onReorder(oldIndex, newIndex, entries, queue, pane, l10n),
      children: <Widget>[
        for (int index = 0; index < entries.length; index++)
          QueueEntryTile(
            key: _entryKey(entries[index]),
            entry: entries[index],
            flatIndex: index,
            queue: queue,
            current: current,
            pane: pane,
            isSelected:
                entries[index].item != null &&
                _selection.contains(entries[index].item!.ref),
            onTapRow: (QueueRef rowRef) => _handleTap(rowRef, pane),
            onToggleRow: _toggleSelected,
            onRemoveRow: (QueueRef rowRef, String title) =>
                unawaited(_removeRow(rowRef, title, l10n)),
            onRowKey: (KeyEvent event, QueueRef rowRef) =>
                _onRowKey(event, rowRef, queue, pane, l10n),
            onClearPlayNext: () => unawaited(
              ref
                  .read(catalogueCommandsProvider)
                  .clearQueue(
                    QueueClearScope.playNext,
                    confirmation: l10n.snackClearedQueue,
                    undoLabel: l10n.snackUndo,
                  ),
            ),
            onShowMore: (QueueSection section) => unawaited(
              ref.read(queuePaneProvider.notifier).loadMore(section),
            ),
          ),
      ],
    );
  }

  /// Stable keys for the reorderable list (one per flat entry kind/ref).
  Key _entryKey(QueueFlatEntry entry) => switch (entry.kind) {
    QueueEntryKind.nowPlaying => const ValueKey<String>('now-playing'),
    QueueEntryKind.playNextHeader => const ValueKey<String>('header-play-next'),
    QueueEntryKind.sourceHeader => const ValueKey<String>('header-source'),
    QueueEntryKind.row => ValueKey<QueueRef>(entry.item!.ref),
    QueueEntryKind.showMore => ValueKey<String>(
      'show-more-${entry.section!.name}',
    ),
  };

  Widget _footer(
    AppLocalizations l10n,
    QueueState? queue,
    Track? current,
    QueuePaneState pane,
  ) {
    final int upcoming = pane.playNextTotal + pane.sourceTotal;
    final bool allLoaded =
        pane.playNextItems.length == pane.playNextTotal &&
        pane.sourceItems.length == pane.sourceTotal;
    // The duration matches the count: upcoming tracks only.
    final double seconds =
        pane.playNextItems.fold<double>(
          0,
          (double sum, QueueItem item) => sum + item.track.durationS,
        ) +
        pane.sourceItems.fold<double>(
          0,
          (double sum, QueueItem item) => sum + item.track.durationS,
        );
    final String summary =
        '${l10n.queueFooterTracks(upcoming)}'
        '${allLoaded && seconds > 0 ? ' · ${formatDuration(seconds)}' : ''}';
    final bool canSave =
        (queue?.playNextLen ?? 0) > 0 || (queue?.sourceLen ?? 0) > 0;
    return Row(
      children: <Widget>[
        const SizedBox(width: 16),
        Expanded(child: Text(summary)),
        TextButton(
          onPressed: canSave ? () => unawaited(_saveFlow(l10n)) : null,
          child: Text(l10n.queueSaveAsPlaylist),
        ),
        const SizedBox(width: 8),
      ],
    );
  }

  void _goToCurrent() {
    if (_scrollController.hasClients) {
      _scrollController.animateTo(
        0,
        duration: const Duration(milliseconds: 250),
        curve: Curves.easeOut,
      );
    }
  }

  Future<void> _saveFlow(AppLocalizations l10n) async {
    final String? name = await showSaveQueueDialog(
      context,
      initialName: defaultQueuePlaylistName(DateTime.now()),
    );
    if (name == null || !mounted) {
      return;
    }
    await ref
        .read(queuePaneProvider.notifier)
        .saveAsPlaylist(name, l10n.snackSavedQueue(name));
  }

  void _toggleSelected(QueueRef rowRef) {
    setState(() {
      if (!_selection.remove(rowRef)) {
        _selection.add(rowRef);
      }
      _anchor = rowRef;
    });
  }

  void _handleTap(QueueRef rowRef, QueuePaneState pane) {
    final HardwareKeyboard keyboard = HardwareKeyboard.instance;
    if (keyboard.isControlPressed || keyboard.isMetaPressed) {
      _toggleSelected(rowRef);
      return;
    }
    if (keyboard.isShiftPressed && _anchor != null) {
      _selectRange(_anchor!, rowRef, pane);
      return;
    }
    _anchor = rowRef;
    unawaited(
      ref
          .read(catalogueCommandsProvider)
          .jumpToQueue(section: rowRef.section, index: rowRef.index),
    );
  }

  void _selectRange(QueueRef anchor, QueueRef target, QueuePaneState pane) {
    if (anchor.section != target.section) {
      _toggleSelected(target);
      return;
    }
    final List<QueueItem> items = anchor.section == QueueSection.playNext
        ? pane.playNextItems
        : pane.sourceItems;
    final int low = anchor.index < target.index ? anchor.index : target.index;
    final int high = anchor.index < target.index ? target.index : anchor.index;
    setState(() {
      _selection.removeWhere(
        (QueueRef selected) => selected.section == anchor.section,
      );
      for (final QueueItem item in items) {
        if (item.ref.index >= low && item.ref.index <= high) {
          _selection.add(item.ref);
        }
      }
    });
  }

  String _titleFor(QueueRef rowRef, QueueState queue, Track? current) {
    if (rowRef == queue.currentRef) {
      return current?.title ?? '';
    }
    final QueuePaneState? pane = ref.read(queuePaneProvider).value;
    if (pane != null) {
      final List<QueueItem> items = rowRef.section == QueueSection.playNext
          ? pane.playNextItems
          : pane.sourceItems;
      for (final QueueItem item in items) {
        if (item.ref == rowRef) {
          return item.track.title;
        }
      }
    }
    return '';
  }

  Future<void> _removeRow(
    QueueRef rowRef,
    String title,
    AppLocalizations l10n,
  ) {
    setState(() => _selection.remove(rowRef));
    return ref
        .read(catalogueCommandsProvider)
        .removeFromQueue(
          section: rowRef.section,
          index: rowRef.index,
          confirmation: l10n.snackRemovedFromQueue(title),
          undoLabel: l10n.snackUndo,
        );
  }

  /// Multi-select remove (§4.6): highest-index-first per section so
  /// not-yet-removed indices stay valid. The engine's undo slot is single,
  /// so only the last removal's Undo survives.
  Future<void> _removeSelected(AppLocalizations l10n) async {
    final List<QueueRef> refs = _selection.toList()
      ..sort((QueueRef a, QueueRef b) {
        if (a.section != b.section) {
          return a.section == QueueSection.playNext ? -1 : 1;
        }
        return b.index.compareTo(a.index);
      });
    final AppSnapshot? snapshot = ref.read(snapshotProvider);
    final QueueState? queue = snapshot?.queue;
    final Track? current = snapshot?.playback.current;
    final Map<QueueRef, String> titles = <QueueRef, String>{
      for (final QueueRef rowRef in refs)
        rowRef: queue == null ? '' : _titleFor(rowRef, queue, current),
    };
    setState(() {
      _selection.clear();
      _anchor = null;
    });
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

  KeyEventResult _onRowKey(
    KeyEvent event,
    QueueRef rowRef,
    QueueState queue,
    QueuePaneState pane,
    AppLocalizations l10n,
  ) {
    if (event is! KeyDownEvent) {
      return KeyEventResult.ignored;
    }
    final bool isCurrent = rowRef == queue.currentRef;
    final LogicalKeyboardKey key = event.logicalKey;
    if (key == LogicalKeyboardKey.delete) {
      if (isCurrent) {
        return KeyEventResult.ignored;
      }
      unawaited(_removeRow(rowRef, _titleFor(rowRef, queue, null), l10n));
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
    } else if (key == LogicalKeyboardKey.arrowDown &&
        rowRef.index < lastIndex) {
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

  void _onReorder(
    int oldIndex,
    int newIndex,
    List<QueueFlatEntry> entries,
    QueueState queue,
    QueuePaneState pane,
    AppLocalizations l10n,
  ) {
    // `onReorderItem` already adjusted newIndex for the removal.
    final int target = newIndex.clamp(0, entries.length - 1);
    final QueueFlatEntry dragged = entries[oldIndex];
    final QueueRef? from = dragged.ref ?? dragged.item?.ref;
    if (from == null) {
      return;
    }
    final QueueRef? to = resolveQueueDropTarget(entries[target], queue, pane);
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
}

/// Thin progress line while the first queue pages load (UX_SPEC §8.2 rule 1).
class _LoadingBar extends StatelessWidget {
  const _LoadingBar();

  @override
  Widget build(BuildContext context) {
    return const Column(
      children: <Widget>[
        LinearProgressIndicator(),
        Expanded(child: SizedBox()),
      ],
    );
  }
}
