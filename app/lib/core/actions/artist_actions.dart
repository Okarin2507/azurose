/// The artist catalogue (WP5.0, UX_SPEC §7.1 "Artist").
///
/// Artist pictures need GAP-B3 (no engine command), so their entries stay in
/// the catalogue but hidden, as the spec's fallback says.
library;

import 'package:flutter/foundation.dart';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_action.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_menu.dart';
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
      gap: 'GAP-B1',
    ),
    CatalogueAction(
      id: 'artist.shuffle',
      labelKey: 'playerShuffle',
      icon: AzuroseIcons.shuffle,
      group: CatalogueGroup.play,
      gap: 'GAP-B1',
    ),
    CatalogueAction(
      id: 'artist.playNext',
      labelKey: 'actionPlayNext',
      icon: AzuroseIcons.skipNext,
      group: CatalogueGroup.play,
      shortcut: 'Ctrl+Enter',
      gap: 'GAP-B1',
    ),
    CatalogueAction(
      id: 'artist.addToQueue',
      labelKey: 'actionAddToQueue',
      icon: AzuroseIcons.queueMusic,
      group: CatalogueGroup.play,
      shortcut: 'Shift+Enter',
      gap: 'GAP-B1',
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

  /// The menu for [target]. Play-all entries wait for key-based engine calls
  /// (GAP-B1); only the UI-only Open entry is visible today.
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    ArtistTarget target,
  ) => catalogueSections(
    definitions: definitions,
    l10n: l10n,
    callbacks: <String, VoidCallback>{
      if (target.onOpen != null) 'artist.open': target.onOpen!,
    },
  );
}
