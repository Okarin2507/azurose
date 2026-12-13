/// The artist catalogue (WP5.0, UX_SPEC §7.1 "Artist").
///
/// Artist pictures need GAP-B3 (no engine command), so their entries stay in
/// the catalogue but hidden, as the spec's fallback says.
library;

import 'dart:async';

import 'package:flutter/foundation.dart';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_menu.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';

/// The artist menu.
abstract final class ArtistActions {
  static const List<CatalogueAction> definitions = <CatalogueAction>[
    CatalogueAction(
      id: 'artist.open',
      labelKey: 'actionOpen',
      icon: AzuroseIcons.chevronRight,
      group: CatalogueGroup.navigate,
      shortcut: 'Alt+Enter',
    ),
    CatalogueAction(
      id: 'artist.play',
      labelKey: 'playerPlay',
      icon: AzuroseIcons.playArrow,
      group: CatalogueGroup.play,
      shortcut: 'Enter',
    ),
    CatalogueAction(
      id: 'artist.shuffle',
      labelKey: 'playerShuffle',
      icon: AzuroseIcons.shuffle,
      group: CatalogueGroup.play,
    ),
    CatalogueAction(
      id: 'artist.playNext',
      labelKey: 'actionPlayNext',
      icon: AzuroseIcons.skipNext,
      group: CatalogueGroup.play,
      shortcut: 'Ctrl+Enter',
    ),
    CatalogueAction(
      id: 'artist.addToQueue',
      labelKey: 'actionAddToQueue',
      icon: AzuroseIcons.queueMusic,
      group: CatalogueGroup.play,
      shortcut: 'Shift+Enter',
    ),
    // TODO(GAP-B3): no engine command for artist pictures yet.
    CatalogueAction(
      id: 'artist.changePicture',
      labelKey: 'actionChangePicture',
      icon: AzuroseIcons.person,
      group: CatalogueGroup.library,
      gap: 'GAP-B3',
    ),
    CatalogueAction(
      id: 'artist.resetPicture',
      labelKey: 'actionResetPicture',
      icon: AzuroseIcons.close,
      group: CatalogueGroup.library,
      gap: 'GAP-B3',
    ),
  ];

  /// The menu for [target].
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    ArtistTarget target,
  ) {
    final bool hasTracks = target.trackKeys.isNotEmpty;
    return catalogueSections(
      definitions: definitions,
      l10n: l10n,
      callbacks: <String, VoidCallback>{
        if (target.onOpen != null) 'artist.open': target.onOpen!,
        if (hasTracks)
          'artist.play': () => unawaited(
            commands.playTracks(
              trackKeys: target.trackKeys,
              kind: PlaySourceKind.artist,
              title: target.name,
            ),
          ),
        if (hasTracks)
          'artist.shuffle': () => unawaited(
            commands.playTracks(
              trackKeys: target.trackKeys,
              kind: PlaySourceKind.artist,
              title: target.name,
              shuffle: true,
            ),
          ),
        if (hasTracks)
          'artist.playNext': () => unawaited(
            commands.playNext(
              target.trackKeys,
              confirmation: l10n.snackPlaysNext(target.trackKeys.length),
            ),
          ),
        if (hasTracks)
          'artist.addToQueue': () => unawaited(
            commands.addToQueue(
              target.trackKeys,
              confirmation: l10n.snackAddedToQueue(target.trackKeys.length),
            ),
          ),
      },
    );
  }
}
