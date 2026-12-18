/// The queue catalogue (WP5.0, UX_SPEC §7.1 "Track", queue rows).
///
/// Play now is one `JumpToQueue`; remove and move use the WP5.16a undo journal
/// and the snackbar/catalogue show its token as Undo.
library;

import 'package:flutter/foundation.dart';

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_menu.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';

/// The queue-row menu.
abstract final class QueueActions {
  static const CatalogueAction playNow = CatalogueAction(
    id: 'queue.playNow',
    labelKey: 'actionPlayNow',
    icon: AzuroseIcons.playArrow,
    group: CatalogueGroup.play,
    shortcut: 'Enter',
  );
  static const CatalogueAction removeFromQueue = CatalogueAction(
    id: 'queue.remove',
    labelKey: 'actionRemoveFromQueue',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
    shortcut: 'Delete',
  );
  static const CatalogueAction moveUp = CatalogueAction(
    id: 'queue.moveUp',
    labelKey: 'actionMoveUp',
    icon: AzuroseIcons.sort,
    group: CatalogueGroup.library,
    shortcut: 'Alt+↑',
  );
  static const CatalogueAction moveDown = CatalogueAction(
    id: 'queue.moveDown',
    labelKey: 'actionMoveDown',
    icon: AzuroseIcons.sort,
    group: CatalogueGroup.library,
    shortcut: 'Alt+↓',
  );
  static const CatalogueAction goToAlbum = CatalogueAction(
    id: 'queue.goToAlbum',
    labelKey: 'actionGoToAlbum',
    icon: AzuroseIcons.album,
    group: CatalogueGroup.navigate,
  );
  static const CatalogueAction goToArtist = CatalogueAction(
    id: 'queue.goToArtist',
    labelKey: 'actionGoToArtist',
    icon: AzuroseIcons.person,
    group: CatalogueGroup.navigate,
  );
  static const CatalogueAction clear = CatalogueAction(
    id: 'queue.clear',
    labelKey: 'actionClearQueue',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction favorite = CatalogueAction(
    id: 'queue.favorite',
    labelKey: 'actionAddToFavorites',
    icon: AzuroseIcons.favorite,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+L',
    gap: 'bridge Collections::ToggleLikeTracks',
  );
  static const CatalogueAction addToPlaylist = CatalogueAction(
    id: 'queue.addToPlaylist',
    labelKey: 'actionAddToPlaylist',
    icon: AzuroseIcons.playlistPlay,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+P',
  );
  static const CatalogueAction editTags = CatalogueAction(
    id: 'queue.editTags',
    labelKey: 'actionEditTags',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+E',
    gap: 'bridge Tags::Save',
  );

  static const List<CatalogueAction> definitions = <CatalogueAction>[
    playNow,
    removeFromQueue,
    moveUp,
    moveDown,
    goToAlbum,
    goToArtist,
    clear,
    favorite,
    addToPlaylist,
    editTags,
  ];

  /// The menu for a queue row.
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    QueueTarget target,
  ) => catalogueSections(
    definitions: definitions,
    l10n: l10n,
    callbacks: <String, VoidCallback>{
      if (target.playable)
        playNow.id: () => unawaited(
          commands.jumpToQueue(section: target.section, index: target.index),
        ),
      removeFromQueue.id: () => unawaited(
        commands.removeFromQueue(
          section: target.section,
          index: target.index,
          confirmation: l10n.snackRemovedFromQueue(target.title),
          undoLabel: l10n.snackUndo,
        ),
      ),
      if (target.canMoveUp)
        moveUp.id: () => unawaited(
          commands.moveInQueue(
            fromSection: target.section,
            fromIndex: target.index,
            toSection: target.section,
            toIndex: target.index - 1,
            confirmation: l10n.snackMovedInQueue,
            undoLabel: l10n.snackUndo,
          ),
        ),
      if (target.canMoveDown)
        moveDown.id: () => unawaited(
          commands.moveInQueue(
            fromSection: target.section,
            fromIndex: target.index,
            toSection: target.section,
            toIndex: target.index + 1,
            confirmation: l10n.snackMovedInQueue,
            undoLabel: l10n.snackUndo,
          ),
        ),
      if (target.onGoToAlbum != null) goToAlbum.id: target.onGoToAlbum!,
      if (target.onGoToArtist != null) goToArtist.id: target.onGoToArtist!,
      if (target.onAddToPlaylist != null)
        addToPlaylist.id: target.onAddToPlaylist!,
    },
  );

  /// The pane-level "Clear queue" action (Clear everything upcoming).
  static List<UiMenuSection> clearMenu(
    CatalogueCommands commands,
    AppLocalizations l10n,
  ) => <UiMenuSection>[
    UiMenuSection(
      actions: <UiMenuAction>[
        UiMenuAction(
          id: clear.id,
          label: l10n.actionClearQueue,
          icon: clear.icon,
          onSelected: () => unawaited(
            commands.clearQueue(
              QueueClearScope.upcoming,
              confirmation: l10n.snackClearedQueue,
              undoLabel: l10n.snackUndo,
            ),
          ),
        ),
      ],
    ),
  ];
}
