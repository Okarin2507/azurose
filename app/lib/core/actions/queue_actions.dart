/// The queue catalogue (WP5.0, UX_SPEC §7.1 "Track", queue rows).
///
/// Play now is one `JumpToQueue`; remove and reorder wait for the GAP-E4 undo
/// journal (WP5.16a), because UX_SPEC §10.4 promises Undo for every queue edit.
library;

import 'package:flutter/foundation.dart';

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_menu.dart';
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
    gap: 'GAP-E4',
  );
  static const CatalogueAction moveUp = CatalogueAction(
    id: 'queue.moveUp',
    labelKey: 'actionMoveUp',
    icon: AzuroseIcons.sort,
    group: CatalogueGroup.library,
    shortcut: 'Alt+↑',
    gap: 'GAP-E4',
  );
  static const CatalogueAction moveDown = CatalogueAction(
    id: 'queue.moveDown',
    labelKey: 'actionMoveDown',
    icon: AzuroseIcons.sort,
    group: CatalogueGroup.library,
    shortcut: 'Alt+↓',
    gap: 'GAP-E4',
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
    gap: 'bridge Collections::AddTracksToPlaylist',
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
      playNow.id: () => unawaited(
        commands.jumpToQueue(section: target.section, index: target.index),
      ),
      if (target.onGoToAlbum != null) goToAlbum.id: target.onGoToAlbum!,
      if (target.onGoToArtist != null) goToArtist.id: target.onGoToArtist!,
    },
  );
}
