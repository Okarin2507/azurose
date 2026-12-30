/// The Album catalogue (WP5.0, UX_SPEC §7.1 "Album").
///
/// The grid card, the album detail header and a selection of albums use this
/// list. Play next / Add to queue use the album-level bridge calls that build
/// the tracks in Rust, so no page of keys crosses FFI (GAP-B1).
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

/// The Album catalogue.
abstract final class AlbumActions {
  static const CatalogueAction open = CatalogueAction(
    id: 'album.open',
    labelKey: 'actionOpen',
    icon: AzuroseIcons.chevronRight,
    group: CatalogueGroup.navigate,
    shortcut: 'Alt+Enter',
  );
  static const CatalogueAction play = CatalogueAction(
    id: 'album.play',
    labelKey: 'playerPlay',
    icon: AzuroseIcons.playArrow,
    group: CatalogueGroup.play,
    shortcut: 'Enter',
  );
  static const CatalogueAction shuffle = CatalogueAction(
    id: 'album.shuffle',
    labelKey: 'playerShuffle',
    icon: AzuroseIcons.shuffle,
    group: CatalogueGroup.play,
  );
  static const CatalogueAction playNext = CatalogueAction(
    id: 'album.playNext',
    labelKey: 'actionPlayNext',
    icon: AzuroseIcons.skipNext,
    group: CatalogueGroup.play,
    shortcut: 'Ctrl+Enter',
  );
  static const CatalogueAction addToQueue = CatalogueAction(
    id: 'album.addToQueue',
    labelKey: 'actionAddToQueue',
    icon: AzuroseIcons.queueMusic,
    group: CatalogueGroup.play,
    shortcut: 'Shift+Enter',
  );
  static const CatalogueAction addAllToFavorites = CatalogueAction(
    id: 'album.addAllToFavorites',
    labelKey: 'actionAddToFavorites',
    icon: AzuroseIcons.favorite,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+L',
    // TODO(GAP-B1): the album-level like needs its track ids; WP5.6 wires the
    // track-level toggle, the album row stays hidden until a scope-level call exists.
    gap: 'GAP-B1: album-scoped Collections::ToggleLikeTracks',
  );
  static const CatalogueAction addToPlaylist = CatalogueAction(
    id: 'album.addToPlaylist',
    labelKey: 'actionAddToPlaylist',
    icon: AzuroseIcons.playlistPlay,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+P',
    gap: 'GAP-B1: Collections::AddTracksToPlaylist bridge call',
  );
  static const CatalogueAction goToArtist = CatalogueAction(
    id: 'album.goToArtist',
    labelKey: 'actionGoToArtist',
    icon: AzuroseIcons.person,
    group: CatalogueGroup.navigate,
  );
  static const CatalogueAction editTags = CatalogueAction(
    id: 'album.editTags',
    labelKey: 'actionEditAlbumTags',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+E',
  );
  static const CatalogueAction changeCover = CatalogueAction(
    id: 'album.changeCover',
    labelKey: 'actionChangeCover',
    icon: AzuroseIcons.album,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction scanReplayGain = CatalogueAction(
    id: 'album.scanReplayGain',
    labelKey: 'actionScanReplayGain',
    icon: AzuroseIcons.equalizer,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction removeFromLibrary = CatalogueAction(
    id: 'album.removeFromLibrary',
    labelKey: 'actionRemoveFromLibrary',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.danger,
    shortcut: 'Shift+Delete',
  );

  static const List<CatalogueAction> definitions = <CatalogueAction>[
    play,
    shuffle,
    playNext,
    addToQueue,
    addAllToFavorites,
    addToPlaylist,
    goToArtist,
    editTags,
    changeCover,
    scanReplayGain,
    open,
    removeFromLibrary,
  ];

  /// The menu for [target].
  ///
  /// Pass [includePlayback] = false from the album detail page where Play,
  /// Shuffle and Add to queue are already primary header controls.
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    AlbumTarget target, {
    bool includePlayback = true,
  }) {
    final Map<String, VoidCallback> callbacks = <String, VoidCallback>{
      if (includePlayback) ...<String, VoidCallback>{
        play.id: () => unawaited(commands.playAlbum(target.albumKey)),
        shuffle.id: () =>
            unawaited(commands.playAlbum(target.albumKey, shuffle: true)),
        playNext.id: () => unawaited(
          commands.insertPlayNextAlbum(
            target.albumKey,
            confirmation: l10n.snackPlaysNext(target.trackCount),
          ),
        ),
        addToQueue.id: () => unawaited(
          commands.addAlbumToQueue(
            target.albumKey,
            confirmation: l10n.snackAddedToQueue(target.trackCount),
          ),
        ),
      },
      scanReplayGain.id: () =>
          unawaited(commands.scanReplayGainAlbum(target.albumKey)),
      if (target.onOpen != null) open.id: target.onOpen!,
      if (target.onGoToArtist != null) goToArtist.id: target.onGoToArtist!,
      if (target.onEditTags != null) editTags.id: target.onEditTags!,
      if (target.onChangeCover != null) changeCover.id: target.onChangeCover!,
      if (target.onRemoveFromLibrary != null)
        removeFromLibrary.id: target.onRemoveFromLibrary!,
    };
    return catalogueSections(
      definitions: definitions,
      l10n: l10n,
      callbacks: callbacks,
    );
  }
}
