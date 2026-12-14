/// One S5 playlist row: the three kinds share the `PlaylistActions` menu, the row
/// `CatalogueKeyShortcuts` and, for custom playlists, a cover tile.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_row_menu.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_rule_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Favorites row.
class PlaylistFavoritesRow extends ConsumerWidget {
  const PlaylistFavoritesRow({
    required this.likedCount,
    required this.selected,
    required this.onSelect,
    super.key,
  });

  final int likedCount;
  final bool selected;
  final ValueChanged<PlaylistRef> onSelect;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    const PlaylistRef target = PlaylistRef.liked();
    final ActionMenuController menu = ActionMenuController();
    return CatalogueKeyShortcuts(
      onOpen: () => onSelect(target),
      onOpenMenu: menu.open,
      child: ListTile(
        selected: selected,
        leading: Icon(
          AzuroseIcons.favorite,
          color: Theme.of(context).colorScheme.primary,
        ),
        title: Text(l10n.playlistsFavorites),
        subtitle: Text(l10n.playlistSongs(likedCount)),
        onTap: () => onSelect(target),
        trailing: PlaylistRowMenu(
          target: PlaylistTarget(
            name: l10n.playlistsFavorites,
            kind: PlaylistKind.liked,
            onOpen: () => onSelect(target),
            onPlay: () => commands.playScope(const TrackScope.liked()),
            onPlayNext: () => commands.playNextScope(
              const TrackScope.liked(),
              confirmation: l10n.snackPlaysNext(1),
            ),
            onAddToQueue: () => commands.addScopeToQueue(
              const TrackScope.liked(),
              confirmation: l10n.snackAddedToQueue(1),
            ),
          ),
          commands: commands,
          tooltip: l10n.actionMoreOptions,
          controller: menu,
        ),
      ),
    );
  }
}

/// One custom playlist row.
class PlaylistCustomRow extends ConsumerWidget {
  const PlaylistCustomRow({
    required this.playlist,
    required this.selected,
    required this.onSelect,
    required this.onRename,
    super.key,
  });

  final PlaylistData playlist;
  final bool selected;
  final ValueChanged<PlaylistRef> onSelect;
  final ValueChanged<PlaylistData> onRename;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlaylistRef target = PlaylistRef.custom(playlist.id);
    final TrackScope scope = target.scope;
    final ActionMenuController menu = ActionMenuController();
    return CatalogueKeyShortcuts(
      onOpen: () => onSelect(target),
      onOpenMenu: menu.open,
      onRename: () => onRename(playlist),
      onDelete: () => unawaited(
        commands.deletePlaylist(
          playlist.id,
          smart: false,
          confirmation: l10n.snackDeletedPlaylist(playlist.name),
          undoLabel: l10n.snackUndo,
        ),
      ),
      child: ListTile(
        selected: selected,
        leading: SizedBox.square(
          dimension: 40,
          child: CoverImage(
            path: playlist.coverArt,
            letter: playlist.name,
            semanticLabel: playlist.name,
          ),
        ),
        title: Text(playlist.name),
        subtitle: Text(l10n.playlistSongs(playlist.trackIds.length)),
        onTap: () => onSelect(target),
        trailing: PlaylistRowMenu(
          target: PlaylistTarget(
            name: playlist.name,
            kind: PlaylistKind.custom,
            playlistId: playlist.id,
            onOpen: () => onSelect(target),
            onPlay: () => commands.playScope(scope),
            onPlayNext: () => commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(1),
            ),
            onAddToQueue: () => commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(1),
            ),
            onRename: () => onRename(playlist),
          ),
          commands: commands,
          tooltip: l10n.actionMoreOptions,
          controller: menu,
        ),
      ),
    );
  }
}

/// One smart playlist row.
class PlaylistSmartRow extends ConsumerWidget {
  const PlaylistSmartRow({
    required this.playlist,
    required this.selected,
    required this.onSelect,
    required this.onEditSmart,
    super.key,
  });

  final SmartPlaylistData playlist;
  final bool selected;
  final ValueChanged<PlaylistRef> onSelect;
  final ValueChanged<SmartPlaylistData> onEditSmart;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlaylistRef target = PlaylistRef.smart(playlist.id);
    final TrackScope scope = target.scope;
    final ActionMenuController menu = ActionMenuController();
    return CatalogueKeyShortcuts(
      onOpen: () => onSelect(target),
      onOpenMenu: menu.open,
      onEditTags: () => onEditSmart(playlist),
      onDelete: () => unawaited(
        commands.deletePlaylist(
          playlist.id,
          smart: true,
          confirmation: l10n.snackDeletedPlaylist(playlist.name),
          undoLabel: l10n.snackUndo,
        ),
      ),
      child: ListTile(
        selected: selected,
        leading: const Icon(AzuroseIcons.tune),
        title: Text(playlist.name),
        subtitle: Text(
          smartRulesSummary(l10n, playlist.rules),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        onTap: () => onSelect(target),
        trailing: PlaylistRowMenu(
          target: PlaylistTarget(
            name: playlist.name,
            kind: PlaylistKind.smart,
            playlistId: playlist.id,
            onOpen: () => onSelect(target),
            onEditRules: () => onEditSmart(playlist),
            onPlay: () => commands.playScope(scope),
            onPlayNext: () => commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(1),
            ),
            onAddToQueue: () => commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(1),
            ),
          ),
          commands: commands,
          tooltip: l10n.actionMoreOptions,
          controller: menu,
        ),
      ),
    );
  }
}
