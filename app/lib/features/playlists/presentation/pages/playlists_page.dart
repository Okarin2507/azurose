/// Playlists (S5, UX_SPEC §4.4): Favorites, custom playlists and smart playlists in labelled
/// sections, with the header ⋮ menu (new smart playlist, settings entry points).
///
/// The list is the WP5.6 surface for O3/O7/S7: create and rename use the one-field dialog, delete
/// confirms only because Undo cannot restore a playlist's id, and a smart row opens the S7 editor.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/confirm_dialog.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_playlist_dialog.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The playlist master list.
class PlaylistsPage extends ConsumerWidget {
  const PlaylistsPage({super.key});

  Future<void> _newPlaylist(BuildContext context, WidgetRef ref) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? name = await showPlaylistNameDialog(
      context,
      title: l10n.playlistCreateTitle,
      initial: '',
    );
    if (name == null || name.trim().isEmpty) {
      return;
    }
    await ref.read(catalogueCommandsProvider).createPlaylist(name.trim());
    ref.read(collectionsProvider.notifier).refresh().ignore();
  }

  Future<void> _rename(
    BuildContext context,
    WidgetRef ref,
    PlaylistData playlist,
  ) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String? name = await showPlaylistNameDialog(
      context,
      title: l10n.playlistRenameTitle,
      initial: playlist.name,
    );
    if (name == null || name.trim().isEmpty) {
      return;
    }
    await ref
        .read(catalogueCommandsProvider)
        .renamePlaylist(playlist.id, name.trim());
    ref.read(collectionsProvider.notifier).refresh().ignore();
  }

  Future<void> _delete(
    BuildContext context,
    WidgetRef ref, {
    required String name,
    required int id,
    required bool smart,
  }) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final bool confirmed = await showConfirmDialog(
      context,
      title: l10n.playlistDeleteTitle(name),
      body: l10n.playlistDeleteBody,
      confirmLabel: l10n.commonDelete,
      cancelLabel: l10n.commonCancel,
      destructive: true,
    );
    if (!confirmed) {
      return;
    }
    await ref
        .read(catalogueCommandsProvider)
        .deletePlaylist(
          id,
          smart: smart,
          confirmation: l10n.playlistDeleted(name),
          undoLabel: l10n.snackUndo,
        );
    ref.read(collectionsProvider.notifier).refresh().ignore();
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
              ListTile(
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
                ListTile(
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
                  onTap: () =>
                      context.go(PlaylistsRoutes.playlist(playlist.id)),
                  trailing: _CustomMenu(
                    onRename: () => _rename(context, ref, playlist),
                    onDelete: () => _delete(
                      context,
                      ref,
                      name: playlist.name,
                      id: playlist.id,
                      smart: false,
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
                ListTile(
                  leading: const Icon(AzuroseIcons.tune),
                  title: Text(playlist.name),
                  subtitle: Text(
                    playlist.rules
                        .map(
                          (SmartRuleData rule) =>
                              '${rule.field} ${smartOpLabel(l10n, rule.op)} ${rule.value}',
                        )
                        .join(' · '),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  onTap: () =>
                      showSmartPlaylistDialog(context, existing: playlist),
                  trailing: IconButton(
                    icon: const Icon(AzuroseIcons.close),
                    tooltip: l10n.commonDelete,
                    onPressed: () => _delete(
                      context,
                      ref,
                      name: playlist.name,
                      id: playlist.id,
                      smart: true,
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

/// The custom playlist row's ⋮ menu (rename, delete).
class _CustomMenu extends StatelessWidget {
  const _CustomMenu({required this.onRename, required this.onDelete});

  final VoidCallback onRename;
  final VoidCallback onDelete;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return PopupMenuButton<String>(
      tooltip: l10n.actionMoreOptions,
      onSelected: (String value) {
        if (value == 'rename') {
          onRename();
        } else {
          onDelete();
        }
      },
      itemBuilder: (BuildContext context) => <PopupMenuEntry<String>>[
        PopupMenuItem<String>(value: 'rename', child: Text(l10n.actionRename)),
        PopupMenuItem<String>(value: 'delete', child: Text(l10n.commonDelete)),
      ],
    );
  }
}
