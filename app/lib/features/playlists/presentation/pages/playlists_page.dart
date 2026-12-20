/// Playlists (S5, UX_SPEC §4.4): Favorites, custom playlists and smart playlists in labelled
/// sections, with the header ⋮ menu (new playlist, new smart playlist, import file, import link,
/// backup and restore).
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
import 'package:azurose/core/util/skeleton_box.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/playlists/application/collections_controller.dart';
import 'package:azurose/features/playlists/application/playlist_import_controller.dart';
import 'package:azurose/features/playlists/presentation/layouts/playlists_wide_layout.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_master_section.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_backup_import_dialog.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_link_import_dialog.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlists_header_bar.dart';
import 'package:azurose/features/playlists/presentation/widgets/smart_playlist_dialog.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/settings/settings.dart';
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

  void _notifyError(String text) => ref
      .read(actionSnackBarProvider)
      .show(SnackMessage(text: text, isError: true));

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

  Future<void> _importFile() async {
    final PlaylistImportActions actions = ref.read(
      playlistImportActionsProvider,
    );
    final String? path;
    try {
      path = await actions.pickFile();
    } on Object catch (error) {
      debugPrint('PlaylistsPage import picker failed: $error');
      if (mounted) {
        _notifyError(_l10n.playlistImportPickerFailed);
      }
      return;
    }
    if (path == null || !mounted) {
      return;
    }
    final String lower = path.toLowerCase();
    if (lower.endsWith('.m3u') || lower.endsWith('.m3u8')) {
      if (await actions.importM3u(path) && mounted) {
        _notify(_l10n.playlistImportStarted);
      }
      return;
    }
    if (!lower.endsWith('.zip')) {
      _notifyError(_l10n.playlistImportUnsupportedFile);
      return;
    }
    final ZipArchiveSummary summary;
    try {
      summary = await actions.inspect(path);
    } on Object catch (error) {
      debugPrint('PlaylistsPage backup inspection failed: $error');
      if (mounted) {
        _notifyError(_l10n.playlistImportFailed);
      }
      return;
    }
    if (!mounted) {
      return;
    }
    bool replace = false;
    if (!summary.isSinglePlaylistExport) {
      final bool? choice = await showBackupImportDialog(context, summary);
      if (choice == null || !mounted) {
        return;
      }
      replace = choice;
    }
    if (await actions.importZip(path, replace: replace) && mounted) {
      _notify(_l10n.playlistImportStarted);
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
                    IconButton(
                      icon: const Icon(AzuroseIcons.add),
                      tooltip: l10n.actionNewPlaylist,
                      onPressed: _newPlaylist,
                    ),
                    PopupMenuButton<String>(
                      tooltip: l10n.actionMoreOptions,
                      onSelected: (String value) {
                        switch (value) {
                          case 'new':
                            unawaited(_newPlaylist());
                          case 'smart':
                            unawaited(showSmartPlaylistDialog(context));
                          case 'import':
                            unawaited(_importFile());
                          case 'link':
                            unawaited(_importLink());
                          case 'backup':
                            GoRouter.of(
                              context,
                            ).go(SettingsRoutes.group('backup'));
                        }
                      },
                      itemBuilder: (BuildContext context) =>
                          <PopupMenuEntry<String>>[
                            PopupMenuItem<String>(
                              value: 'new',
                              child: Text(l10n.actionNewPlaylist),
                            ),
                            PopupMenuItem<String>(
                              value: 'smart',
                              child: Text(l10n.actionNewSmartPlaylist),
                            ),
                            PopupMenuItem<String>(
                              value: 'import',
                              child: Text(l10n.playlistImportFile),
                            ),
                            PopupMenuItem<String>(
                              value: 'link',
                              child: Text(l10n.playlistImportLink),
                            ),
                            PopupMenuItem<String>(
                              value: 'backup',
                              child: Text(l10n.playlistsBackupRestore),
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
            loading: () => ListView(
              padding: const EdgeInsets.all(16),
              children: const <Widget>[
                SkeletonBox(height: 56),
                SizedBox(height: 12),
                SkeletonBox(height: 56),
                SizedBox(height: 12),
                SkeletonBox(height: 56),
                SizedBox(height: 12),
                SkeletonBox(height: 56),
                SizedBox(height: 12),
                SkeletonBox(height: 56),
              ],
            ),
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
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    PlaylistsHeaderBar(
                      customCount: data.playlists.length,
                      smartCount: data.smart?.length ?? 0,
                      onCreatePlaylist: _newPlaylist,
                      onCreateSmart: () =>
                          unawaited(showSmartPlaylistDialog(context)),
                      onImport: () => unawaited(_importFile()),
                      onImportLink: () => unawaited(_importLink()),
                      onOpenBackup: () => GoRouter.of(
                        context,
                      ).go(SettingsRoutes.group('backup')),
                    ),
                    Expanded(
                      child: PlaylistsWideLayout(
                        master: master,
                        detail: _selected == null
                            ? StateMessage(
                                icon: AzuroseIcons.playlistPlay,
                                title: l10n.playlistsSelectPrompt,
                              )
                            : Align(
                                alignment: Alignment.topCenter,
                                child: ConstrainedBox(
                                  constraints: const BoxConstraints(
                                    maxWidth: 960,
                                  ),
                                  child: PlaylistDetailPage(
                                    playlist: _selected!,
                                    embedded: true,
                                    onResetSelection: () => setState(
                                      () =>
                                          _selected = const PlaylistRef.liked(),
                                    ),
                                  ),
                                ),
                              ),
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
        );
      },
    );
  }
}
