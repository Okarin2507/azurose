/// The selection catalogue (WP5.0, UX_SPEC §7.1 "Selection").
///
/// A multi-selection of tracks is one command with all keys; WP5.15b wires the
/// favorite, playlist and tag entries now that the bridge and the dialogs
/// exist, so a pointer multi-select reaches "Add to playlist" in two steps.
/// A selection has no "Go to…" because it has no single target.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_menu.dart';
import 'package:azurose/core/bridge/models/track_scope.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';

/// The selection menu.
abstract final class SelectionActions {
  static const CatalogueAction play = CatalogueAction(
    id: 'selection.play',
    labelKey: 'playerPlay',
    icon: AzuroseIcons.playArrow,
    group: CatalogueGroup.play,
    shortcut: 'Enter',
  );
  static const CatalogueAction playNext = CatalogueAction(
    id: 'selection.playNext',
    labelKey: 'actionPlayNext',
    icon: AzuroseIcons.skipNext,
    group: CatalogueGroup.play,
    shortcut: 'Ctrl+Enter',
  );
  static const CatalogueAction addToQueue = CatalogueAction(
    id: 'selection.addToQueue',
    labelKey: 'actionAddToQueue',
    icon: AzuroseIcons.queueMusic,
    group: CatalogueGroup.play,
    shortcut: 'Shift+Enter',
  );
  static const CatalogueAction addToFavorites = CatalogueAction(
    id: 'selection.addToFavorites',
    labelKey: 'actionAddToFavorites',
    icon: AzuroseIcons.favorite,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+L',
  );
  static const CatalogueAction addToPlaylist = CatalogueAction(
    id: 'selection.addToPlaylist',
    labelKey: 'actionAddToPlaylist',
    icon: AzuroseIcons.playlistAdd,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+P',
  );
  static const CatalogueAction editTags = CatalogueAction(
    id: 'selection.editTags',
    labelKey: 'actionEditTags',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+E',
  );
  static const CatalogueAction removeFromLibrary = CatalogueAction(
    id: 'selection.removeFromLibrary',
    labelKey: 'actionRemoveFromLibrary',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.danger,
    shortcut: 'Shift+Delete',
    gap: 'bridge Library::DeleteAlbums',
  );

  static const List<CatalogueAction> definitions = <CatalogueAction>[
    play,
    playNext,
    addToQueue,
    addToFavorites,
    addToPlaylist,
    editTags,
    removeFromLibrary,
  ];

  /// The menu for a track selection. Set [includeInlineActions] to false when
  /// the surrounding selection bar already exposes Play / Play next / Add to
  /// queue / Add to playlist inline.
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    SelectionTarget target, {
    bool includeInlineActions = true,
  }) => catalogueSections(
    definitions: definitions,
    l10n: l10n,
    callbacks: <String, VoidCallback>{
      if (includeInlineActions) ...<String, VoidCallback>{
        play.id: () =>
            unawaited(commands.playTracks(trackKeys: target.trackKeys)),
        playNext.id: () => unawaited(
          commands.playNext(
            target.trackKeys,
            confirmation: l10n.snackPlaysNext(target.trackKeys.length),
          ),
        ),
        addToQueue.id: () => unawaited(
          commands.addToQueue(
            target.trackKeys,
            confirmation: l10n.snackAddedToQueue(target.trackKeys.length),
          ),
        ),
        if (target.onAddToPlaylist != null)
          addToPlaylist.id: target.onAddToPlaylist!,
      },
      if (target.onAddToFavorites != null)
        addToFavorites.id: target.onAddToFavorites!,
      if (target.onEditTags != null) editTags.id: target.onEditTags!,
    },
  );

  /// The menu for an album selection: the same entries, but Play / Play next /
  /// Add to queue go through `TrackScope.albumKeys`, so the engine expands the
  /// albums in Rust instead of Dart sending every track key.
  static List<UiMenuSection> albumMenu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    SelectionTarget target,
  ) {
    final TrackScope scope = TrackScope.albumKeys(target.albumKeys);
    return catalogueSections(
      definitions: definitions,
      l10n: l10n,
      callbacks: <String, VoidCallback>{
        play.id: () => unawaited(commands.playScope(scope)),
        playNext.id: () => unawaited(
          commands.playNextScope(
            scope,
            confirmation: l10n.snackPlaysNext(target.albumTrackCount),
          ),
        ),
        addToQueue.id: () => unawaited(
          commands.addScopeToQueue(
            scope,
            confirmation: l10n.snackAddedToQueue(target.albumTrackCount),
          ),
        ),
        if (target.onAddToFavorites != null)
          addToFavorites.id: target.onAddToFavorites!,
        if (target.onAddToPlaylist != null)
          addToPlaylist.id: target.onAddToPlaylist!,
        if (target.onEditTags != null) editTags.id: target.onEditTags!,
      },
    );
  }
}
