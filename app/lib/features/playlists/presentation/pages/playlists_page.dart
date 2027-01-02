/// Playlists (S5, UX_SPEC §4.4): Favorites, custom playlists and smart playlists in labelled
/// sections, with the header ⋮ menu for Spotify / YouTube Music link import (whole-app file
/// backup and import live exclusively in Settings).
///
/// On Expanded (>= 840 dp) the page is a master-detail pair: the list on the left and the S6 pane
/// on the right. Compact and Medium keep the pushed S6 route. Every row menu is
/// `PlaylistActions.menu` (§7 principle 9), and the desktop drop targets are WP5.14's.
library;

import 'dart:async';

import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_master_section.dart';
import 'package:azurose/features/playlists/presentation/sections/playlists_wide_section.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_link_import_dialog.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlists_loading_skeleton.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_playlist_dialog.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The playlist master list.
class PlaylistsPage extends ConsumerStatefulWidget {
  const PlaylistsPage({super.key});

  @override
  ConsumerState<PlaylistsPage> createState() => _PlaylistsPageState();
}

class _PlaylistsPageState extends ConsumerState<PlaylistsPage> {
  /// The Expanded pane's selection: Favorites first, like Library's Artists
  /// pane (UX_SPEC §4.4 wireframe).
  PlaylistRef? _selected = const PlaylistRef.liked();

  /// Expanded starts at 840 dp (UX_SPEC §1.3, §4.4).
  static const double _listDetailWidth = 840;

  AppLocalizations get _l10n => AppLocalizations.of(context);

  void _notify(String text) =>
      ref.read(actionSnackBarProvider).show(SnackMessage(text: text));

  String _route(PlaylistRef playlist) => switch (playlist.kind) {
    PlaylistDetailKind.liked => PlaylistsRoutes.liked,
    PlaylistDetailKind.custom => PlaylistsRoutes.custom(playlist.id!),
    PlaylistDetailKind.smart => PlaylistsRoutes.smart(playlist.id!),
  };

  Future<void> _newPlaylist() async {
    final String? name = await showPlaylistNameDialog(
      context,
      title: _l10n.playlistCreateTitle,
      initial: '',
    );
    if (!mounted || name == null || name.trim().isEmpty) {
      return;
    }
    await ref.read(catalogueCommandsProvider).createPlaylist(name.trim());
    if (mounted) {
      await ref.read(collectionsProvider.notifier).refresh();
    }
  }

  Future<void> _rename(PlaylistData playlist) async {
    final String? name = await showPlaylistNameDialog(
      context,
      title: _l10n.playlistRenameTitle,
      initial: playlist.name,
    );
    if (!mounted || name == null || name.trim().isEmpty) {
      return;
    }
    await ref
        .read(catalogueCommandsProvider)
        .renamePlaylist(playlist.id, name.trim());
    if (mounted) {
      await ref.read(collectionsProvider.notifier).refresh();
    }
  }

  Future<void> _importLink() async {
    final String? name = await showPlaylistLinkImportDialog(context);
    if (name != null && mounted) {
      _notify(_l10n.snackAddedToPlaylist(name));
    }
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = _l10n;
    final AsyncValue<CollectionsSnapshot> collections = ref.watch(
      collectionsProvider,
    );
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints page) {
        final bool widePage = page.maxWidth >= _listDetailWidth;
        return Scaffold(
          appBar: widePage
              ? null
              : AppBar(
                  title: Text(l10n.navPlaylists),
                  actions: <Widget>[
                    PopupMenuButton<String>(
                      tooltip: l10n.actionMoreOptions,
                      onSelected: (String value) {
                        if (value == 'link') {
                          unawaited(_importLink());
                        }
                      },
                      itemBuilder: (BuildContext context) =>
                          <PopupMenuEntry<String>>[
                            PopupMenuItem<String>(
                              value: 'link',
                              child: Text(l10n.playlistImportLink),
                            ),
                          ],
                    ),
                  ],
                ),
          floatingActionButton: page.maxWidth < 600
              ? FloatingActionButton(
                  tooltip: l10n.actionNewPlaylist,
                  onPressed: _newPlaylist,
                  child: const Icon(AzuroseIcons.add),
                )
              : null,
          body: collections.when(
            // Initial load (WP5.19a): skeleton rows in place of a blank flash
            // while the collections snapshot arrives.
            loading: () => const PlaylistsLoadingSkeleton(),
            error: (Object error, StackTrace stack) => StateMessage(
              icon: AzuroseIcons.close,
              title: l10n.playlistsLoadError,
              body: l10n.playlistsLoadErrorBody,
              actionLabel: l10n.libraryRetry,
              onAction: () => ref.read(collectionsProvider.notifier).refresh(),
            ),
            data: (CollectionsSnapshot data) => LayoutBuilder(
              builder: (BuildContext context, BoxConstraints c) {
                final bool wide = c.maxWidth >= _listDetailWidth;
                void select(PlaylistRef playlist) {
                  if (wide) {
                    setState(() => _selected = playlist);
                  } else {
                    context.go(_route(playlist));
                  }
                }

                final Widget master = PlaylistMasterSection(
                  data: data,
                  selected: wide ? _selected : null,
                  onSelect: select,
                  onCreatePlaylist: _newPlaylist,
                  onCreateSmart: () =>
                      unawaited(showSmartPlaylistDialog(context)),
                  onRename: (PlaylistData playlist) =>
                      unawaited(_rename(playlist)),
                  onEditSmart: (SmartPlaylistData playlist) => unawaited(
                    showSmartPlaylistDialog(context, existing: playlist),
                  ),
                );
                if (!wide) {
                  return master;
                }
                return PlaylistsWideSection(
                  data: data,
                  selected: _selected,
                  onSelect: (PlaylistRef playlist) =>
                      setState(() => _selected = playlist),
                  onResetSelection: () =>
                      setState(() => _selected = const PlaylistRef.liked()),
                  onCreatePlaylist: _newPlaylist,
                  onCreateSmart: () =>
                      unawaited(showSmartPlaylistDialog(context)),
                  onRename: (PlaylistData playlist) =>
                      unawaited(_rename(playlist)),
                  onEditSmart: (SmartPlaylistData playlist) => unawaited(
                    showSmartPlaylistDialog(context, existing: playlist),
                  ),
                  onImportLink: () => unawaited(_importLink()),
                );
              },
            ),
          ),
        );
      },
    );
  }
}
