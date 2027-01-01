/// The Track catalogue (WP5.0, UX_SPEC §7.1 "Track").
///
/// It is the one list for track rows, the selection bar, the player's current
/// track and search hits. Order is the spec's: play group, library group,
/// navigate group, danger group. Entries whose engine or bridge support is
/// missing stay defined with their GAP id and are hidden until it lands.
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

/// The Track catalogue.
abstract final class TrackActions {
  static const CatalogueAction play = CatalogueAction(
    id: 'track.play',
    labelKey: 'playerPlay',
    icon: AzuroseIcons.playArrow,
    group: CatalogueGroup.play,
    shortcut: 'Enter',
  );
  static const CatalogueAction playNext = CatalogueAction(
    id: 'track.playNext',
    labelKey: 'actionPlayNext',
    icon: AzuroseIcons.skipNext,
    group: CatalogueGroup.play,
    shortcut: 'Ctrl+Enter',
  );
  static const CatalogueAction addToQueue = CatalogueAction(
    id: 'track.addToQueue',
    labelKey: 'actionAddToQueue',
    icon: AzuroseIcons.queueMusic,
    group: CatalogueGroup.play,
    shortcut: 'Shift+Enter',
  );
  static const CatalogueAction addToFavorites = CatalogueAction(
    id: 'track.addToFavorites',
    labelKey: 'actionAddToFavorites',
    icon: AzuroseIcons.favorite,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+L',
  );
  static const CatalogueAction addToPlaylist = CatalogueAction(
    id: 'track.addToPlaylist',
    labelKey: 'actionAddToPlaylist',
    icon: AzuroseIcons.playlistPlay,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+P',
  );
  static const CatalogueAction removeFromPlaylist = CatalogueAction(
    id: 'track.removeFromPlaylist',
    labelKey: 'actionRemoveFromPlaylist',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
    shortcut: 'Delete',
  );
  static const CatalogueAction removeFromQueue = CatalogueAction(
    id: 'track.removeFromQueue',
    labelKey: 'actionRemoveFromQueue',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
    shortcut: 'Delete',
    // TODO(GAP-E4): WP5.16a adds the undo journal; the row is not removable
    // from a menu until the Undo promise of UX_SPEC §10.4 can be kept.
    gap: 'GAP-E4',
  );
  static const CatalogueAction moveUp = CatalogueAction(
    id: 'track.moveUp',
    labelKey: 'actionMoveUp',
    icon: AzuroseIcons.sort,
    group: CatalogueGroup.library,
    shortcut: 'Alt+↑',
  );
  static const CatalogueAction moveDown = CatalogueAction(
    id: 'track.moveDown',
    labelKey: 'actionMoveDown',
    icon: AzuroseIcons.sort,
    group: CatalogueGroup.library,
    shortcut: 'Alt+↓',
  );
  static const CatalogueAction goToAlbum = CatalogueAction(
    id: 'track.goToAlbum',
    labelKey: 'actionGoToAlbum',
    icon: AzuroseIcons.album,
    group: CatalogueGroup.navigate,
  );
  static const CatalogueAction goToArtist = CatalogueAction(
    id: 'track.goToArtist',
    labelKey: 'actionGoToArtist',
    icon: AzuroseIcons.person,
    group: CatalogueGroup.navigate,
  );
  static const CatalogueAction editTags = CatalogueAction(
    id: 'track.editTags',
    labelKey: 'actionEditTags',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+E',
  );

  /// The catalogue in display order.
  static const List<CatalogueAction> definitions = <CatalogueAction>[
    play,
    playNext,
    addToQueue,
    addToFavorites,
    addToPlaylist,
    removeFromPlaylist,
    removeFromQueue,
    moveUp,
    moveDown,
    goToAlbum,
    goToArtist,
    editTags,
  ];

  /// The menu for [target].
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    TrackTarget target,
  ) {
    final Map<String, VoidCallback> callbacks = <String, VoidCallback>{
      if (target.playable && target.includePlaybackActions)
        play.id: () {
          if (target.onPlay != null) {
            target.onPlay!();
            return;
          }
          final List<String>? context = target.contextTrackKeys;
          if (context != null && context.isNotEmpty) {
            unawaited(
              commands.playTracks(
                trackKeys: context,
                kind: target.sourceKind,
                title: target.sourceTitle,
                key: target.sourceKey,
                start: target.contextStart,
              ),
            );
          } else if (target.albumKey != null) {
            unawaited(
              commands.playAlbum(target.albumKey!, start: target.albumStart),
            );
          } else {
            unawaited(
              commands.playTracks(trackKeys: <String>[target.trackKey]),
            );
          }
        },
      if (target.playable && target.includePlaybackActions)
        playNext.id: () => unawaited(
          commands.playNext(<String>[
            target.trackKey,
          ], confirmation: l10n.snackPlaysNext(1)),
        ),
      if (target.playable && target.includePlaybackActions)
        addToQueue.id: () => unawaited(
          commands.addToQueue(<String>[
            target.trackKey,
          ], confirmation: l10n.snackAddedToQueue(1)),
        ),
      if (target.includeFavorite)
        addToFavorites.id: () =>
            unawaited(commands.toggleLikeTracks(<String>[target.trackKey])),
      if (target.onAddToPlaylist != null)
        addToPlaylist.id: target.onAddToPlaylist!,
      if (target.onRemoveFromPlaylist != null)
        removeFromPlaylist.id: target.onRemoveFromPlaylist!,
      if (target.onMoveUp != null) moveUp.id: target.onMoveUp!,
      if (target.onMoveDown != null) moveDown.id: target.onMoveDown!,
      if (target.onEditTags != null) editTags.id: target.onEditTags!,
      if (target.onGoToAlbum != null) goToAlbum.id: target.onGoToAlbum!,
      if (target.onGoToArtist != null) goToArtist.id: target.onGoToArtist!,
    };
    return catalogueSections(
      definitions: definitions,
      l10n: l10n,
      callbacks: callbacks,
    );
  }
}
