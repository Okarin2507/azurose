/// The "Up next" tab of the supporting pane (WP5.4, UX_SPEC §4.6 S9).
///
/// Three blocks in one reorderable list: Now playing, "Play next" (the
/// user section, O-15) and "Next from {source}", so rows drag within and
/// across sections through the engine's `MoveInQueue` (GAP-E2) and every
/// edit goes through `core/actions` — remove, clear and move land on the
/// single-slot Undo snackbar (§10.4). This widget owns only page state
/// (selection, scroll); entry rendering is `QueueEntryTile`'s, gestures
/// are `queue_row_actions.dart`'s, pages are `queuePaneProvider`'s.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/state/transient_back_controller.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/core/actions/catalogue_drop_target.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/sections/queue_footer_section.dart';
import 'package:azurose/features/player/presentation/sections/queue_overflow_section.dart';
import 'package:azurose/features/player/presentation/sections/queue_selection_section.dart';
import 'package:azurose/features/player/presentation/widgets/queue/queue_entries_view.dart';
import 'package:azurose/features/player/presentation/widgets/queue/queue_flat_entries.dart';
import 'package:azurose/features/player/presentation/widgets/queue/queue_minimal_list.dart';
import 'package:azurose/features/player/presentation/widgets/queue/queue_row_actions.dart';
import 'package:azurose/features/player/presentation/widgets/queue/save_queue_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/motion.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

/// The queue tab: Now playing, Play next, Next from {source}.
class UpNextTab extends ConsumerStatefulWidget {
  const UpNextTab({
    this.swipeToDismiss = false,
    this.minimal = false,
    super.key,
  });

  /// Compact/Medium full-player tabs (UX_SPEC §4.6): rows dismiss by
  /// swipe (WP5.3 review round 1, fix 11) in addition to the remove
  /// button; wide pane/layer rows keep the button only.
  final bool swipeToDismiss;

  /// Legacy-iced-style simplified upcoming list for the full player glass card:
  /// hides the duplicate Now playing row, section headers, drag handles,
  /// durations, overflow menus and bottom footer.
  final bool minimal;

  @override
  ConsumerState<UpNextTab> createState() => _UpNextTabState();
}

class _UpNextTabState extends ConsumerState<UpNextTab> {
  late final TransientBackController _back;
  final ScrollController _scrollController = ScrollController();

  @override
  void initState() {
    super.initState();
    _back = ref.read(transientBackProvider);
  }

  final QueueSelectionState _selection = QueueSelectionState();

  @override
  void dispose() {
    _back.unregister(this);
    _scrollController.dispose();
    super.dispose();
  }

  /// Queue selection is a §2.3 transient layer on compact/Android.
  void _syncBackLayer() {
    final TransientBackController back = _back;
    if (_selection.selection.isNotEmpty) {
      back.register(this, () {
        if (!mounted) {
          return false;
        }
        setState(_selection.clear);
        return true;
      });
    } else {
      back.unregister(this);
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<QueuePaneState> async = ref.watch(queuePaneProvider);
    final QueuePaneState? pane = async.value;
    if (widget.minimal) {
      if (async.hasError && pane == null) {
        return StateMessage(
          icon: AzuroseIcons.queueMusic,
          title: l10n.queueLoadError,
          actionLabel: l10n.libraryRetry,
          onAction: () => ref.read(queuePaneProvider.notifier).retry(),
        );
      }
      if (pane == null) {
        return const _LoadingBar();
      }
      return QueueMinimalList(
        pane: pane,
        scrollController: _scrollController,
        onJump: (QueueRef target) => unawaited(
          ref
              .read(catalogueCommandsProvider)
              .jumpToQueue(section: target.section, index: target.index),
        ),
        onRemove: (QueueRef rowRef, String title) =>
            unawaited(_removeRow(rowRef, title, l10n)),
        onShowMore: (QueueSection section) =>
            unawaited(ref.read(queuePaneProvider.notifier).loadMore(section)),
      );
    }
    _syncBackLayer();
    final (QueueState? queue, Track? current) = ref.watch(
      projectionProvider.select(
        (ProjectionState s) =>
            (s.snapshot?.queue, s.snapshot?.playback.current),
      ),
    );
    // A new revision renumbers rows; a stale selection clears with it.
    ref.listen<AsyncValue<QueuePaneState>>(queuePaneProvider, (_, next) {
      final int? revision = next.value?.revision;
      if (revision != null && _selection.syncRevision(revision)) {
        setState(() {});
      }
    });
    final bool canSave = current != null || (pane != null && !pane.isEmpty);
    final List<QueueFlatEntry> entries = pane != null && queue != null
        ? buildQueueFlatEntries(queue, current, pane)
        : const <QueueFlatEntry>[];
    // Low heights (stacked wide layer at 900x500, fix 8): the fixed
    // header + footer alone overflow the tab, so the footer drops out
    // under 180dp of tab height instead of throwing a RenderFlex error.
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final bool showFooter =
            pane != null &&
            (current != null || !pane.isEmpty) &&
            constraints.maxHeight >= 180;
        final Widget overflowMenu = QueueOverflowSection(
          queue: queue,
          pane: pane,
          canSave: canSave,
          onSave: () => unawaited(_saveFlow(l10n)),
          onGoToCurrent: _goToCurrent,
        );
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            if (!_selection.isEmpty)
              QueueSelectionSection(
                selectedCount: _selection.length,
                onRemoveSelected: () => unawaited(
                  removeSelectedQueueRows(
                    ref: ref,
                    selection: _selection,
                    l10n: l10n,
                    titleFor: (QueueRef rowRef) =>
                        _titleFor(rowRef, queue, current),
                    onCleared: () => setState(() {}),
                  ),
                ),
                onClearSelection: () => setState(_selection.clear),
              )
            else if (!showFooter)
              Align(alignment: Alignment.centerRight, child: overflowMenu),
            Expanded(
              child: CatalogueDropTarget(
                // The pane's background (and its empty/error states) appends
                // to "Play next"; a row-level target handles the position.
                onAccept: (CatalogueDrag drag) => _acceptDrop(drag, null),
                child: async.hasError && pane == null
                    ? StateMessage(
                        icon: AzuroseIcons.queueMusic,
                        title: l10n.queueLoadError,
                        actionLabel: l10n.libraryRetry,
                        onAction: () =>
                            ref.read(queuePaneProvider.notifier).retry(),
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
                    : QueueEntriesView(
                        swipeToDismiss: widget.swipeToDismiss,
                        entries: entries,
                        queue: queue,
                        current: current,
                        pane: pane,
                        selection: _selection.selection,
                        scrollController: _scrollController,
                        onReorderItem: (int oldIndex, int newIndex) =>
                            handleQueueReorder(
                              ref: ref,
                              l10n: l10n,
                              entries: entries,
                              oldIndex: oldIndex,
                              newIndex: newIndex,
                              queue: queue,
                              pane: pane,
                            ),
                        onDropDrag: _acceptDrop,
                        onTapRow: (QueueRef rowRef) => setState(
                          () => queueRowTap(
                            rowRef: rowRef,
                            pane: pane,
                            selection: _selection,
                            jump: (QueueRef target) => unawaited(
                              ref
                                  .read(catalogueCommandsProvider)
                                  .jumpToQueue(
                                    section: target.section,
                                    index: target.index,
                                  ),
                            ),
                          ),
                        ),
                        onToggleRow: (QueueRef rowRef) =>
                            setState(() => _selection.toggle(rowRef)),
                        onRemoveRow: (QueueRef rowRef, String title) =>
                            unawaited(_removeRow(rowRef, title, l10n)),
                        onRowKey: (KeyEvent event, QueueRef rowRef) =>
                            handleQueueRowKey(
                              event: event,
                              rowRef: rowRef,
                              queue: queue,
                              pane: pane,
                              l10n: l10n,
                              ref: ref,
                              titleFor: (QueueRef target) =>
                                  _titleFor(target, queue, current),
                              removeRow: (QueueRef target, String title) =>
                                  _removeRow(target, title, l10n),
                            ),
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
                          ref
                              .read(queuePaneProvider.notifier)
                              .loadMore(section),
                        ),
                      ),
              ),
            ),
            if (showFooter)
              QueueFooterSection(
                pane: pane,
                overflowMenu: _selection.isEmpty ? overflowMenu : null,
              ),
          ],
        );
      },
    );
  }

  void _goToCurrent() {
    if (!_scrollController.hasClients) {
      return;
    }
    if (MediaQuery.disableAnimationsOf(context)) {
      _scrollController.jumpTo(0);
      return;
    }
    final AzuroseMotion motion =
        Theme.of(context).extension<AzuroseMotion>() ??
        AzuroseMotion.expressive;
    _scrollController.animateTo(
      0,
      duration: motion.mediumDuration,
      curve: motion.emphasizedDecelerate,
    );
  }

  Future<void> _saveFlow(AppLocalizations l10n) async {
    final String? name = await showSaveQueueDialog(
      context,
      initialName: l10n.queueSaveDefaultName(
        DateFormat('yyyy-MM-dd').format(DateTime.now()),
      ),
    );
    if (name == null || !mounted) {
      return;
    }
    await ref
        .read(queuePaneProvider.notifier)
        .saveAsPlaylist(name, l10n.snackSavedQueue(name));
  }

  String _titleFor(QueueRef rowRef, QueueState? queue, Track? current) {
    if (queue != null && rowRef == queue.currentRef) {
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

  /// A dropped track, selection or album joins "Play next" (WP5.14,
  /// UX_SPEC §5.4): at [playNextIndex] when the pointer hovered a user row,
  /// appended at the section's end everywhere else.
  void _acceptDrop(CatalogueDrag drag, int? playNextIndex) {
    unawaited(
      acceptQueueDrop(
        ref: ref,
        queue: ref.read(projectionProvider).snapshot?.queue,
        l10n: AppLocalizations.of(context),
        drag: drag,
        playNextIndex: playNextIndex,
      ),
    );
  }

  Future<void> _removeRow(
    QueueRef rowRef,
    String title,
    AppLocalizations l10n,
  ) {
    setState(() => _selection.selection.remove(rowRef));
    return ref
        .read(catalogueCommandsProvider)
        .removeFromQueue(
          section: rowRef.section,
          index: rowRef.index,
          confirmation: l10n.snackRemovedFromQueue(title),
          undoLabel: l10n.snackUndo,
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
        AzuroseLinearProgress(),
        Expanded(child: SizedBox()),
      ],
    );
  }
}
