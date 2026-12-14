/// Playlists (S5, UX_SPEC §4.4): Favorites, custom playlists and smart playlists in labelled
/// sections, with the header ⋮ menu (new smart playlist, settings entry points).
///
/// The list is the WP5.6 surface for O3/O7/S7: create and rename use the one-field dialog, delete
/// goes through the catalogue's Undo-only path (GAP-E4 landed), and a smart row opens the S7
/// editor. Every row menu is `PlaylistActions.menu` (§7 principle 9). WP5.14 adds the desktop
/// drop targets: a row takes dragged tracks or albums (the Favorites row only adds), and a smart
/// row refuses every drop because its contents come from rules.
library;

import 'dart:async';

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/catalogue_drag.dart';
import 'package:azurose/core/util/catalogue_drop_target.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_drop.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_playlist_dialog.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_rule_row.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The playlist master list.
class PlaylistsPage extends ConsumerWidget {
  const PlaylistsPage({super.key});

  Future<void> _newPlaylist(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final CollectionsController controller = ref.read(
      collectionsProvider.notifier,
    );
    final String? name = await showPlaylistNameDialog(
      context,
      title: l10n.playlistCreateTitle,
      initial: '',
    );
    if (!context.mounted || name == null || name.trim().isEmpty) {
      return;
    }
    await commands.createPlaylist(name.trim());
    if (!context.mounted) {
      return;
    }
    await controller.refresh();
  }

  Future<void> _rename(
    BuildContext context,
    WidgetRef ref,
    PlaylistData playlist,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final CatalogueCommands commands = ref.read(catalogueCommandsProvider);
    final CollectionsController controller = ref.read(
      collectionsProvider.notifier,
    );
    final String? name = await showPlaylistNameDialog(
      context,
      title: l10n.playlistRenameTitle,
      initial: playlist.name,
    );
    if (!context.mounted || name == null || name.trim().isEmpty) {
      return;
    }
    await commands.renamePlaylist(playlist.id, name.trim());
    if (!context.mounted) {
      return;
    }
    await controller.refresh();
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final AsyncValue<CollectionsSnapshot> collections = ref.watch(
      collectionsProvider,
    );
    return Scaffold(
      appBar: AppBar(
        title: Text(l10n.navPlaylists),
        actions: <Widget>[
          IconButton(
            icon: const Icon(AzuroseIcons.add),
            tooltip: l10n.actionNewSmartPlaylist,
            onPressed: () => showSmartPlaylistDialog(context),
          ),
          PopupMenuButton<String>(
            tooltip: l10n.actionMoreOptions,
            onSelected: (String value) {
              if (value == 'smart') {
                showSmartPlaylistDialog(context);
              } else if (value == 'new') {
                _newPlaylist(context, ref);
              }
            },
            itemBuilder: (BuildContext context) => <PopupMenuEntry<String>>[
              PopupMenuItem<String>(
                value: 'new',
                child: Text(l10n.actionNewPlaylist),
              ),
              PopupMenuItem<String>(
                value: 'smart',
                child: Text(l10n.actionNewSmartPlaylist),
              ),
            ],
          ),
        ],
      ),
      body: collections.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        error: (Object error, StackTrace stack) =>
            Center(child: Text(l10n.libraryLoadErrorBody)),
        data: (CollectionsSnapshot data) {
          final List<PlaylistData> custom = data.playlists;
          final List<SmartPlaylistData> smart =
              data.smart ?? const <SmartPlaylistData>[];
          return ListView(
            children: <Widget>[
              CatalogueDropTarget(
                onAccept: (CatalogueDrag drag) => unawaited(
                  dropOnFavorites(
                    ref: ref,
                    context: context,
                    l10n: l10n,
                    data: data,
                    drag: drag,
                  ),
                ),
                child: ListTile(
                  leading: Icon(
                    AzuroseIcons.favorite,
                    color: Theme.of(context).colorScheme.primary,
                  ),
                  title: Text(l10n.playlistsFavorites),
                  subtitle: Text(l10n.playlistSongs(data.liked.length)),
                  onTap: () => ref
                      .read(catalogueCommandsProvider)
                      .playScope(const TrackScope.liked()),
                ),
              ),
              const Divider(),
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
                child: Text(
                  l10n.playlistsCustomSection,
                  style: Theme.of(context).textTheme.titleSmall,
                ),
              ),
              if (custom.isEmpty)
                ListTile(
                  title: Text(l10n.playlistsEmpty),
                  subtitle: Text(l10n.playlistsEmptyBody),
                  trailing: TextButton(
                    onPressed: () => _newPlaylist(context, ref),
                    child: Text(l10n.actionNewPlaylist),
                  ),
                ),
              for (final PlaylistData playlist in custom)
                CatalogueDropTarget(
                  onAccept: (CatalogueDrag drag) => unawaited(
                    dropOnPlaylist(
                      ref: ref,
                      context: context,
                      l10n: l10n,
                      playlist: playlist,
                      drag: drag,
                    ),
                  ),
                  child: ListTile(
                    leading: SizedBox.square(
                      dimension: 40,
                      child: CoverImage(
                        path: playlist.coverArt,
                        letter: playlist.name,
                        semanticLabel: playlist.name,
                      ),
                    ),
                    title: Text(playlist.name),
                    subtitle: Text(
                      l10n.playlistSongs(playlist.trackIds.length),
                    ),
                    onTap: () =>
                        context.go(PlaylistsRoutes.playlist(playlist.id)),
                    trailing: _PlaylistMenu(
                      target: PlaylistTarget(
                        name: playlist.name,
                        kind: PlaylistKind.custom,
                        playlistId: playlist.id,
                        onOpen: () =>
                            context.go(PlaylistsRoutes.playlist(playlist.id)),
                        onRename: () => _rename(context, ref, playlist),
                      ),
                    ),
                  ),
                ),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  icon: const Icon(AzuroseIcons.add),
                  label: Text(l10n.actionNewPlaylist),
                  onPressed: () => _newPlaylist(context, ref),
                ),
              ),
              const Divider(),
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
                child: Text(
                  l10n.playlistsSmartSection,
                  style: Theme.of(context).textTheme.titleSmall,
                ),
              ),
              for (final SmartPlaylistData playlist in smart)
                CatalogueDropTarget(
                  // A smart playlist's order and contents are computed from
                  // its rules, so it refuses every drop (WP5.14, §5.4).
                  accepts: false,
                  onAccept: (CatalogueDrag drag) {},
                  child: ListTile(
                    leading: const Icon(AzuroseIcons.tune),
                    title: Text(playlist.name),
                    subtitle: Text(
                      smartRulesSummary(l10n, playlist.rules),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    onTap: () =>
                        showSmartPlaylistDialog(context, existing: playlist),
                    trailing: _PlaylistMenu(
                      target: PlaylistTarget(
                        name: playlist.name,
                        kind: PlaylistKind.smart,
                        playlistId: playlist.id,
                        onOpen: () => showSmartPlaylistDialog(
                          context,
                          existing: playlist,
                        ),
                        onEditRules: () => showSmartPlaylistDialog(
                          context,
                          existing: playlist,
                        ),
                      ),
                    ),
                  ),
                ),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  icon: const Icon(AzuroseIcons.add),
                  label: Text(l10n.actionNewSmartPlaylist),
                  onPressed: () => showSmartPlaylistDialog(context),
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}

/// One row's `PlaylistActions.menu` in the official `MenuAnchor` container.
class _PlaylistMenu extends ConsumerStatefulWidget {
  const _PlaylistMenu({required this.target});

  final PlaylistTarget target;

  @override
  ConsumerState<_PlaylistMenu> createState() => _PlaylistMenuState();
}

class _PlaylistMenuState extends ConsumerState<_PlaylistMenu> {
  final ActionMenuController _controller = ActionMenuController();

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return ActionMenuButton(
      controller: _controller,
      tooltip: l10n.actionMoreOptions,
      sections: PlaylistActions.menu(
        ref.read(catalogueCommandsProvider),
        l10n,
        widget.target,
      ),
    );
  }
}
