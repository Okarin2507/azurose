/// The S5 playlist master list (UX_SPEC §4.4): Favorites, custom playlists and smart playlists in
/// labelled sections, each row a desktop drop target and a `PlaylistActions.menu`.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/core/actions/catalogue_drop_target.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_drop.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlist_rows.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// The playlist master list.
class PlaylistMasterSection extends ConsumerWidget {
  const PlaylistMasterSection({
    required this.data,
    required this.selected,
    required this.onSelect,
    required this.onCreatePlaylist,
    required this.onCreateSmart,
    required this.onRename,
    required this.onEditSmart,
    this.showCreatePlaylist = true,
    super.key,
  });

  final CollectionsSnapshot data;

  /// The Expanded pane's current row, or null.
  final PlaylistRef? selected;
  final ValueChanged<PlaylistRef> onSelect;
  final VoidCallback onCreatePlaylist;
  final VoidCallback onCreateSmart;
  final ValueChanged<PlaylistData> onRename;
  final ValueChanged<SmartPlaylistData> onEditSmart;

  /// False on compact phones where the page's FAB already owns "New playlist".
  final bool showCreatePlaylist;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Color hairline = Theme.of(context).colorScheme.outlineVariant
        .withValues(alpha: 0.45);
    final List<PlaylistData> custom = data.playlists;
    final List<SmartPlaylistData> smart =
        data.smart ?? const <SmartPlaylistData>[];
    final bool wide = selected != null;
    return ListView(
      padding: EdgeInsets.symmetric(vertical: wide ? 8 : 0),
      scrollCacheExtent: const ScrollCacheExtent.pixels(640),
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
          child: _pillInset(
            PlaylistFavoritesRow(
              likedCount: data.liked.length,
              selected: selected == const PlaylistRef.liked(),
              onSelect: onSelect,
            ),
          ),
        ),
        _divider(hairline, wide: wide),
        _heading(context, l10n.playlistsCustomSection),
        if (custom.isEmpty)
          ListTile(
            title: Text(l10n.playlistsEmpty),
            subtitle: Text(l10n.playlistsEmptyBody),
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
            child: _pillInset(
              PlaylistCustomRow(
                playlist: playlist,
                selected: selected == PlaylistRef.custom(playlist.id),
                onSelect: onSelect,
                onRename: onRename,
              ),
            ),
          ),
        if (showCreatePlaylist)
          _createAction(
            wide: wide,
            label: l10n.actionNewPlaylist,
            onPressed: onCreatePlaylist,
          ),
        _divider(hairline, wide: wide),
        _heading(context, l10n.playlistsSmartSection),
        for (final SmartPlaylistData playlist in smart)
          CatalogueDropTarget(
            // A smart playlist's order and contents are computed from its
            // rules, so it refuses every drop (WP5.14, §5.4).
            accepts: false,
            onAccept: (CatalogueDrag drag) {},
            child: _pillInset(
              PlaylistSmartRow(
                playlist: playlist,
                selected: selected == PlaylistRef.smart(playlist.id),
                onSelect: onSelect,
                onEditSmart: onEditSmart,
              ),
            ),
          ),
        _createAction(
          wide: wide,
          label: l10n.actionNewSmartPlaylist,
          onPressed: onCreateSmart,
        ),
      ],
    );
  }

  /// Inset the selection highlight only in the wide master-detail pane; the
  /// compact page keeps its original flush ListTile layout.
  Widget _pillInset(Widget child) => selected == null
      ? child
      : Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
          child: child,
        );

  Widget _divider(Color hairline, {required bool wide}) => Padding(
    padding: EdgeInsets.symmetric(
      horizontal: wide ? 12 : 0,
      vertical: wide ? 8 : 0,
    ),
    child: Divider(height: 1, color: hairline),
  );

  Widget _createAction({
    required bool wide,
    required String label,
    required VoidCallback onPressed,
  }) => Padding(
    padding: EdgeInsets.symmetric(horizontal: wide ? 12 : 8, vertical: 4),
    child: Align(
      alignment: Alignment.centerLeft,
      child: TextButton.icon(
        icon: const Icon(AzuroseIcons.add, size: 18),
        label: Text(label),
        onPressed: onPressed,
      ),
    ),
  );

  Widget _heading(BuildContext context, String text) {
    final ThemeData theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 16, 6),
      child: Text(
        text,
        style: theme.textTheme.labelLarge?.copyWith(
          color: theme.colorScheme.onSurfaceVariant,
        ),
      ),
    );
  }
}
