/// The Up next pane's overflow menu row (WP5.4, UX_SPEC §4.6).
///
/// "Save queue as playlist…", "Clear play next" (hidden while a play-next
/// track is playing), "Clear queue" and "Go to current track". Commands
/// go through `core/actions`, so the clears carry their Undo snackbar.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The pane header's ⋮ row.
class QueueOverflowSection extends ConsumerWidget {
  const QueueOverflowSection({
    required this.queue,
    required this.pane,
    required this.canSave,
    required this.onSave,
    required this.onGoToCurrent,
    super.key,
  });

  final QueueState? queue;
  final QueuePaneState? pane;

  /// Whether there is anything to save (a playing or upcoming track).
  final bool canSave;
  final VoidCallback onSave;
  final VoidCallback onGoToCurrent;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final bool currentInPlayNext =
        queue?.currentRef?.section == QueueSection.playNext;
    // "Clear play next" only while the user section holds upcoming items.
    final bool canClearPlayNext =
        !currentInPlayNext && (pane?.playNextTotal ?? 0) > 0;
    final List<UiMenuAction> primaryActions = <UiMenuAction>[
      if (canSave)
        UiMenuAction(
          id: 'queue.saveAsPlaylist',
          label: l10n.actionSaveQueueAsPlaylist,
          icon: AzuroseIcons.playlistAdd,
          onSelected: onSave,
        ),
      UiMenuAction(
        id: 'queue.goToCurrent',
        label: l10n.queueGoToCurrent,
        icon: AzuroseIcons.queueMusic,
        onSelected: onGoToCurrent,
      ),
    ];
    final List<UiMenuAction> clearActions = <UiMenuAction>[
      if (canClearPlayNext)
        UiMenuAction(
          id: 'queue.clearPlayNext',
          label: l10n.queueClearPlayNext,
          icon: AzuroseIcons.delete,
          danger: true,
          onSelected: () => unawaited(
            commands.clearQueue(
              QueueClearScope.playNext,
              confirmation: l10n.snackClearedQueue,
              undoLabel: l10n.snackUndo,
            ),
          ),
        ),
      UiMenuAction(
        id: 'queue.clear',
        label: l10n.actionClearQueue,
        icon: AzuroseIcons.delete,
        danger: true,
        onSelected: () => unawaited(
          commands.clearQueue(
            QueueClearScope.upcoming,
            confirmation: l10n.snackClearedQueue,
            undoLabel: l10n.snackUndo,
          ),
        ),
      ),
    ];
    return ActionMenuButton(
      tooltip: l10n.queueOpenMenu,
      icon: AzuroseIcons.moreVert,
      sections: <UiMenuSection>[
        UiMenuSection(actions: primaryActions),
        UiMenuSection(actions: clearActions, danger: true),
      ],
    );
  }
}
