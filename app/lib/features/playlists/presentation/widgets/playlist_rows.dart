/// One S5 playlist row: the three kinds share the `PlaylistActions` menu, the row
/// `CatalogueKeyShortcuts` and, for custom playlists, a cover tile.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_detail_controller.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_row_menu.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_selection_tile.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_rule_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The Favorites row.
class PlaylistFavoritesRow extends ConsumerStatefulWidget {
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
  ConsumerState<PlaylistFavoritesRow> createState() =>
      _PlaylistFavoritesRowState();
}

class _PlaylistFavoritesRowState extends ConsumerState<PlaylistFavoritesRow> {
  /// One controller for the row's menu, shared with `Menu` / `Shift+F10`.
  final ActionMenuController _menu = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlaylistDetailActions actions = ref.read(
      playlistDetailActionsProvider,
    );
    const PlaylistRef target = PlaylistRef.liked();
    const TrackScope scope = TrackScope.liked();
    return CatalogueKeyShortcuts(
      onPlay: () => commands.playScope(scope),
      onOpen: () => widget.onSelect(target),
      onOpenMenu: _menu.open,
      onPlayNext: () =>
          commands.playNextScope(scope, confirmation: l10n.snackPlaysNext(1)),
      onAddToQueue: () => commands.addScopeToQueue(
        scope,
        confirmation: l10n.snackAddedToQueue(1),
      ),
      child: PlaylistSelectionTile(
        selected: widget.selected,
        leading: Icon(
          AzuroseIcons.favorite,
          color: widget.selected
              ? Theme.of(context).colorScheme.onSecondaryContainer
              : Theme.of(context).colorScheme.primary,
        ),
        title: Text(l10n.playlistsFavorites),
        subtitle: Text(l10n.playlistSongs(widget.likedCount)),
        onTap: () => widget.onSelect(target),
        trailing: PlaylistRowMenu(
          target: PlaylistTarget(
            name: l10n.playlistsFavorites,
            kind: PlaylistKind.liked,
            onOpen: () => widget.onSelect(target),
            onPlay: () => commands.playScope(scope),
            onShuffle: () => commands.playScope(scope, shuffle: true),
            onPlayNext: () => commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(1),
            ),
            onAddToQueue: () => commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(1),
            ),
            onExportM3u8: () =>
                fire(actions.exportM3u8(target, l10n.playlistsFavorites, l10n)),
          ),
          commands: commands,
          tooltip: l10n.actionMoreOptions,
          controller: _menu,
        ),
      ),
    );
  }
}

/// One custom playlist row.
class PlaylistCustomRow extends ConsumerStatefulWidget {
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
  ConsumerState<PlaylistCustomRow> createState() => _PlaylistCustomRowState();
}

class _PlaylistCustomRowState extends ConsumerState<PlaylistCustomRow> {
  final ActionMenuController _menu = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlaylistDetailActions actions = ref.read(
      playlistDetailActionsProvider,
    );
    final PlaylistRef target = PlaylistRef.custom(widget.playlist.id);
    final TrackScope scope = target.scope;
    return CatalogueKeyShortcuts(
      onPlay: () => commands.playScope(scope),
      onOpen: () => widget.onSelect(target),
      onOpenMenu: _menu.open,
      onRename: () => widget.onRename(widget.playlist),
      onDelete: () => unawaited(
        commands.deletePlaylist(
          widget.playlist.id,
          smart: false,
          confirmation: l10n.snackDeletedPlaylist(widget.playlist.name),
          undoLabel: l10n.snackUndo,
        ),
      ),
      onPlayNext: () =>
          commands.playNextScope(scope, confirmation: l10n.snackPlaysNext(1)),
      onAddToQueue: () => commands.addScopeToQueue(
        scope,
        confirmation: l10n.snackAddedToQueue(1),
      ),
      child: PlaylistSelectionTile(
        selected: widget.selected,
        leading: SizedBox.square(
          dimension: 40,
          child: CoverImage(
            path: widget.playlist.coverArt,
            decodeExtent: 40,
            letter: widget.playlist.name,
            semanticLabel: widget.playlist.name,
          ),
        ),
        title: Text(widget.playlist.name),
        subtitle: Text(l10n.playlistSongs(widget.playlist.trackIds.length)),
        onTap: () => widget.onSelect(target),
        trailing: PlaylistRowMenu(
          target: PlaylistTarget(
            name: widget.playlist.name,
            kind: PlaylistKind.custom,
            playlistId: widget.playlist.id,
            onOpen: () => widget.onSelect(target),
            onPlay: () => commands.playScope(scope),
            onShuffle: () => commands.playScope(scope, shuffle: true),
            onPlayNext: () => commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(1),
            ),
            onAddToQueue: () => commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(1),
            ),
            onRename: () => widget.onRename(widget.playlist),
            onChangeCover: () => fire(actions.changeCover(target, l10n)),
            onRemoveCover: widget.playlist.coverArt == null
                ? null
                : () => fire(actions.removeCover(target)),
            onExportM3u8: () =>
                fire(actions.exportM3u8(target, widget.playlist.name, l10n)),
            onExportZip: () =>
                fire(actions.exportZip(target, widget.playlist.name, l10n)),
          ),
          commands: commands,
          tooltip: l10n.actionMoreOptions,
          controller: _menu,
        ),
      ),
    );
  }
}

/// One smart playlist row.
class PlaylistSmartRow extends ConsumerStatefulWidget {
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
  ConsumerState<PlaylistSmartRow> createState() => _PlaylistSmartRowState();
}

class _PlaylistSmartRowState extends ConsumerState<PlaylistSmartRow> {
  final ActionMenuController _menu = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final PlaylistDetailActions actions = ref.read(
      playlistDetailActionsProvider,
    );
    final PlaylistRef target = PlaylistRef.smart(widget.playlist.id);
    final TrackScope scope = target.scope;
    return CatalogueKeyShortcuts(
      onPlay: () => commands.playScope(scope),
      onOpen: () => widget.onSelect(target),
      onOpenMenu: _menu.open,
      onEditTags: () => widget.onEditSmart(widget.playlist),
      onDelete: () => unawaited(
        commands.deletePlaylist(
          widget.playlist.id,
          smart: true,
          confirmation: l10n.snackDeletedPlaylist(widget.playlist.name),
          undoLabel: l10n.snackUndo,
        ),
      ),
      onPlayNext: () =>
          commands.playNextScope(scope, confirmation: l10n.snackPlaysNext(1)),
      onAddToQueue: () => commands.addScopeToQueue(
        scope,
        confirmation: l10n.snackAddedToQueue(1),
      ),
      child: PlaylistSelectionTile(
        selected: widget.selected,
        leading: const Icon(AzuroseIcons.tune),
        title: Text(widget.playlist.name),
        subtitle: Text(
          smartRulesSummary(l10n, widget.playlist.rules),
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
        ),
        onTap: () => widget.onSelect(target),
        trailing: PlaylistRowMenu(
          target: PlaylistTarget(
            name: widget.playlist.name,
            kind: PlaylistKind.smart,
            playlistId: widget.playlist.id,
            onOpen: () => widget.onSelect(target),
            onEditRules: () => widget.onEditSmart(widget.playlist),
            onPlay: () => commands.playScope(scope),
            onShuffle: () => commands.playScope(scope, shuffle: true),
            onPlayNext: () => commands.playNextScope(
              scope,
              confirmation: l10n.snackPlaysNext(1),
            ),
            onAddToQueue: () => commands.addScopeToQueue(
              scope,
              confirmation: l10n.snackAddedToQueue(1),
            ),
            onExportM3u8: () =>
                fire(actions.exportM3u8(target, widget.playlist.name, l10n)),
          ),
          commands: commands,
          tooltip: l10n.actionMoreOptions,
          controller: _menu,
        ),
      ),
    );
  }
}
