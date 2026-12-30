/// The playlist catalogue (WP5.0, UX_SPEC §7.1 "Playlist, Favorites, Smart").
///
/// Rename, covers and export still need bridge calls, so those entries stay
/// defined with their gap and hidden. Delete uses the WP5.16a undo journal:
/// the engine announces a token and the snackbar offers Undo.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_menu.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';

/// The playlist menu.
abstract final class PlaylistActions {
  static const CatalogueAction open = CatalogueAction(
    id: 'playlist.open',
    labelKey: 'actionOpen',
    icon: AzuroseIcons.chevronRight,
    group: CatalogueGroup.navigate,
    shortcut: 'Alt+Enter',
  );
  static const CatalogueAction play = CatalogueAction(
    id: 'playlist.play',
    labelKey: 'playerPlay',
    icon: AzuroseIcons.playArrow,
    group: CatalogueGroup.play,
    shortcut: 'Enter',
  );
  static const CatalogueAction shuffle = CatalogueAction(
    id: 'playlist.shuffle',
    labelKey: 'playerShuffle',
    icon: AzuroseIcons.shuffle,
    group: CatalogueGroup.play,
  );
  static const CatalogueAction playNext = CatalogueAction(
    id: 'playlist.playNext',
    labelKey: 'actionPlayNext',
    icon: AzuroseIcons.skipNext,
    group: CatalogueGroup.play,
    shortcut: 'Ctrl+Enter',
  );
  static const CatalogueAction addToQueue = CatalogueAction(
    id: 'playlist.addToQueue',
    labelKey: 'actionAddToQueue',
    icon: AzuroseIcons.queueMusic,
    group: CatalogueGroup.play,
    shortcut: 'Shift+Enter',
  );
  static const CatalogueAction rename = CatalogueAction(
    id: 'playlist.rename',
    labelKey: 'actionRename',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'F2',
  );
  static const CatalogueAction changeCover = CatalogueAction(
    id: 'playlist.changeCover',
    labelKey: 'actionChangeCover',
    icon: AzuroseIcons.album,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction removeCover = CatalogueAction(
    id: 'playlist.removeCover',
    labelKey: 'actionRemoveCover',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction editRules = CatalogueAction(
    id: 'playlist.editRules',
    labelKey: 'actionEditRules',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+E',
  );
  static const CatalogueAction delete = CatalogueAction(
    id: 'playlist.delete',
    labelKey: 'actionDeletePlaylist',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.danger,
    shortcut: 'Delete',
  );

  static const List<CatalogueAction> definitions = <CatalogueAction>[
    // TODO(GAP-B1): list-level creation entries; the bridge create calls are
    // not exposed yet.
    CatalogueAction(
      id: 'playlist.new',
      labelKey: 'actionNewPlaylist',
      icon: AzuroseIcons.add,
      group: CatalogueGroup.library,
      gap: 'bridge Collections::CreatePlaylist',
    ),
    CatalogueAction(
      id: 'playlist.newSmart',
      labelKey: 'actionNewSmartPlaylist',
      icon: AzuroseIcons.add,
      group: CatalogueGroup.library,
      gap: 'bridge Collections::SaveSmartPlaylist',
    ),
    play,
    shuffle,
    playNext,
    addToQueue,
    rename,
    changeCover,
    removeCover,
    editRules,
    open,
    delete,
  ];

  /// The management menu for [target] (playback controls live on the playlist
  /// detail header; individual playlist export is unified under Settings backup).
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    PlaylistTarget target,
  ) => catalogueSections(
    definitions: definitions,
    l10n: l10n,
    callbacks: <String, VoidCallback>{
      if (target.onOpen != null) 'playlist.open': target.onOpen!,
      if (target.kind == PlaylistKind.custom && target.onRename != null)
        'playlist.rename': target.onRename!,
      if (target.kind == PlaylistKind.custom && target.onChangeCover != null)
        'playlist.changeCover': target.onChangeCover!,
      if (target.kind == PlaylistKind.custom && target.onRemoveCover != null)
        'playlist.removeCover': target.onRemoveCover!,
      if (target.kind == PlaylistKind.smart && target.onEditRules != null)
        'playlist.editRules': target.onEditRules!,
      if (target.kind != PlaylistKind.liked && target.playlistId != null)
        'playlist.delete': () => unawaited(
          commands.deletePlaylist(
            target.playlistId!,
            smart: target.kind == PlaylistKind.smart,
            confirmation: l10n.snackDeletedPlaylist(target.name),
            undoLabel: l10n.snackUndo,
          ),
        ),
    },
  );
}
