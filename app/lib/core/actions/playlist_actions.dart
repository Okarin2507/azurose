/// The playlist catalogue (WP5.0, UX_SPEC §7.1 "Playlist, Favorites, Smart").
///
/// Bridge support for rename, covers, export and delete does not exist yet, so
/// those entries stay defined with their gap and hidden. Delete also waits for
/// the GAP-E4 undo journal: until then the spec's fallback is a confirm dialog,
/// which WP5.6 owns.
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
    // TODO(GAP-B1): no bridge wrapper for Collections::RenamePlaylist.
    gap: 'GAP-B1: Collections::RenamePlaylist bridge call',
  );
  static const CatalogueAction changeCover = CatalogueAction(
    id: 'playlist.changeCover',
    labelKey: 'actionChangeCover',
    icon: AzuroseIcons.album,
    group: CatalogueGroup.library,
    gap: 'bridge Collections::SetPlaylistCover',
  );
  static const CatalogueAction removeCover = CatalogueAction(
    id: 'playlist.removeCover',
    labelKey: 'actionRemoveCover',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.library,
    gap: 'bridge Collections::RemovePlaylistCover',
  );
  static const CatalogueAction editRules = CatalogueAction(
    id: 'playlist.editRules',
    labelKey: 'actionEditRules',
    icon: AzuroseIcons.tune,
    group: CatalogueGroup.library,
    shortcut: 'Ctrl+E',
  );
  static const CatalogueAction exportM3u8 = CatalogueAction(
    id: 'playlist.exportM3u8',
    labelKey: 'actionExportM3U8',
    icon: AzuroseIcons.fullscreen,
    group: CatalogueGroup.library,
    gap: 'bridge Playlists::ExportPlaylistM3u8',
  );
  static const CatalogueAction exportZip = CatalogueAction(
    id: 'playlist.exportZip',
    labelKey: 'actionExportZip',
    icon: AzuroseIcons.folderOpen,
    group: CatalogueGroup.library,
    gap: 'bridge Playlists::ExportPlaylistZip',
  );
  static const CatalogueAction delete = CatalogueAction(
    id: 'playlist.delete',
    labelKey: 'actionDeletePlaylist',
    icon: AzuroseIcons.close,
    group: CatalogueGroup.danger,
    shortcut: 'Delete',
    // TODO(GAP-E4): undo lands with WP5.16a; until then WP5.6 shows the
    // §8.3 confirm dialog. The bridge call itself is also missing.
    gap: 'GAP-E4: Collections::DeletePlaylist bridge call',
  );

  static const List<CatalogueAction> definitions = <CatalogueAction>[
    play,
    shuffle,
    playNext,
    addToQueue,
    rename,
    changeCover,
    removeCover,
    editRules,
    exportM3u8,
    exportZip,
    open,
    delete,
  ];

  /// The menu for [target].
  static List<UiMenuSection> menu(
    CatalogueCommands commands,
    AppLocalizations l10n,
    PlaylistTarget target,
  ) {
    final bool hasTracks = target.trackKeys.isNotEmpty;
    final PlaySourceKind kind = switch (target.kind) {
      PlaylistKind.custom => PlaySourceKind.playlist,
      PlaylistKind.liked => PlaySourceKind.liked,
      PlaylistKind.smart => PlaySourceKind.smartPlaylist,
    };
    final String? key = target.kind == PlaylistKind.liked
        ? null
        : target.playlistId?.toString();
    return catalogueSections(
      definitions: definitions,
      l10n: l10n,
      callbacks: <String, VoidCallback>{
        if (target.onOpen != null) open.id: target.onOpen!,
        if (hasTracks)
          play.id: () => unawaited(
            commands.playTracks(
              trackKeys: target.trackKeys,
              kind: kind,
              title: target.name,
              key: key,
            ),
          ),
        if (hasTracks)
          shuffle.id: () => unawaited(
            commands.playTracks(
              trackKeys: target.trackKeys,
              kind: kind,
              title: target.name,
              key: key,
              shuffle: true,
            ),
          ),
        if (hasTracks)
          playNext.id: () => unawaited(
            commands.playNext(
              target.trackKeys,
              confirmation: l10n.snackPlaysNext(target.trackKeys.length),
            ),
          ),
        if (hasTracks)
          addToQueue.id: () => unawaited(
            commands.addToQueue(
              target.trackKeys,
              confirmation: l10n.snackAddedToQueue(target.trackKeys.length),
            ),
          ),
        if (target.kind == PlaylistKind.smart && target.onEditRules != null)
          editRules.id: target.onEditRules!,
      },
    );
  }
}
