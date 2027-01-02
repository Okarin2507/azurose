/// The artist catalogue (WP5.0, UX_SPEC §7.1 "Artist").
///
/// Play-all uses the key-based artist scope (GAP-B1, closed by WP5.16b), so no
/// track list crosses the FFI. Picture entries use GAP-B3 (closed by WP5.16c);
/// Change picture stays hidden until the WP5.6 file picker supplies a path.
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

/// The artist menu.
abstract final class ArtistActions {
  static const CatalogueAction open = CatalogueAction(
    id: 'artist.open',
    labelKey: 'actionOpen',
    icon: AzuroseIcons.chevronRight,
    group: CatalogueGroup.navigate,
    shortcut: 'Alt+Enter',
  );
  static const CatalogueAction play = CatalogueAction(
    id: 'artist.play',
    labelKey: 'playerPlay',
    icon: AzuroseIcons.playArrow,
    group: CatalogueGroup.play,
    shortcut: 'Enter',
  );
  static const CatalogueAction shuffle = CatalogueAction(
    id: 'artist.shuffle',
    labelKey: 'playerShuffle',
    icon: AzuroseIcons.shuffle,
    group: CatalogueGroup.play,
  );
  static const CatalogueAction playNext = CatalogueAction(
    id: 'artist.playNext',
    labelKey: 'actionPlayNext',
    icon: AzuroseIcons.skipNext,
    group: CatalogueGroup.play,
    shortcut: 'Ctrl+Enter',
  );
  static const CatalogueAction addToQueue = CatalogueAction(
    id: 'artist.addToQueue',
    labelKey: 'actionAddToQueue',
    icon: AzuroseIcons.queueMusic,
    group: CatalogueGroup.play,
    shortcut: 'Shift+Enter',
  );
  static const CatalogueAction changePicture = CatalogueAction(
    id: 'artist.changePicture',
    labelKey: 'actionChangePicture',
    icon: AzuroseIcons.person,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction resetPicture = CatalogueAction(
    id: 'artist.resetPicture',
    labelKey: 'actionResetPicture',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
  );
  static const CatalogueAction refreshPicture = CatalogueAction(
    id: 'artist.refreshPicture',
    labelKey: 'actionRefreshPicture',
    icon: AzuroseIcons.refresh,
    group: CatalogueGroup.library,
  );

  static const List<CatalogueAction> definitions = <CatalogueAction>[
    play,
    shuffle,
    playNext,
    addToQueue,
    changePicture,
    resetPicture,
    refreshPicture,
    open,
  ];

  /// The menu for [target]. Without an [ArtistTarget.artistKey] only the
  /// UI-only Open entry can show, because every other entry needs the
  /// key-based artist scope.
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    ArtistTarget target, {
    bool includePlayback = true,
  }) {
    final String? key = target.artistKey;
    final TrackScope scope = TrackScope.artist(key ?? '');
    return catalogueSections(
      definitions: definitions,
      l10n: l10n,
      callbacks: <String, VoidCallback>{
        if (key != null) ...<String, VoidCallback>{
          if (includePlayback) ...<String, VoidCallback>{
            play.id: () => unawaited(commands.playScope(scope)),
            shuffle.id: () =>
                unawaited(commands.playScope(scope, shuffle: true)),
          },
          playNext.id: () => unawaited(
            commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(target.trackCount),
            ),
          ),
          addToQueue.id: () => unawaited(
            commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(target.trackCount),
            ),
          ),
          if (target.onChangePicture != null)
            changePicture.id: target.onChangePicture!,
          resetPicture.id: () => unawaited(commands.resetArtistPicture(key)),
          refreshPicture.id: () => unawaited(
            commands.refreshArtistPicture(
              artistKey: key,
              artistName: target.name,
            ),
          ),
        },
        if (target.onOpen != null) open.id: target.onOpen!,
      },
    );
  }
}
