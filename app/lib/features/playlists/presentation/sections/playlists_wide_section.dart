/// The wide Playlists body: the single-row action header above the S5 master
/// sidebar and the S6 detail pane. Switching playlists cross-fades and slides
/// the detail with the official M3 motion tokens (instant when animations are
/// disabled).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/layouts/playlists_wide_layout.dart';
import 'package:azurose/features/playlists/presentation/pages/playlist_detail_page.dart';
import 'package:azurose/features/playlists/presentation/sections/playlist_master_section.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlists_header_bar.dart';
import 'package:azurose/features/playlists/presentation/widgets/playlists_pane_switcher.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The Expanded and wider Playlists destination.
class PlaylistsWideSection extends StatelessWidget {
  const PlaylistsWideSection({
    required this.data,
    required this.selected,
    required this.onSelect,
    required this.onResetSelection,
    required this.onCreatePlaylist,
    required this.onCreateSmart,
    required this.onRename,
    required this.onEditSmart,
    required this.onImport,
    required this.onImportLink,
    required this.onOpenBackup,
    super.key,
  });

  final CollectionsSnapshot data;
  final PlaylistRef? selected;
  final ValueChanged<PlaylistRef> onSelect;
  final VoidCallback onResetSelection;
  final VoidCallback onCreatePlaylist;
  final VoidCallback onCreateSmart;
  final ValueChanged<PlaylistData> onRename;
  final ValueChanged<SmartPlaylistData> onEditSmart;
  final VoidCallback onImport;
  final VoidCallback onImportLink;
  final VoidCallback onOpenBackup;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final Widget detail = selected == null
        ? StateMessage(
            icon: AzuroseIcons.playlistPlay,
            title: l10n.playlistsSelectPrompt,
          )
        : Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 960),
              child: PlaylistDetailPage(
                playlist: selected!,
                embedded: true,
                onResetSelection: onResetSelection,
              ),
            ),
          );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        PlaylistsHeaderBar(
          customCount: data.playlists.length,
          smartCount: data.smart?.length ?? 0,
          onCreatePlaylist: onCreatePlaylist,
          onCreateSmart: onCreateSmart,
          onImport: onImport,
          onImportLink: onImportLink,
          onOpenBackup: onOpenBackup,
        ),
        Expanded(
          child: PlaylistsWideLayout(
            master: PlaylistMasterSection(
              data: data,
              selected: selected,
              onSelect: onSelect,
              onCreatePlaylist: onCreatePlaylist,
              onCreateSmart: onCreateSmart,
              onRename: onRename,
              onEditSmart: onEditSmart,
            ),
            detail: PlaylistsPaneSwitcher(
              child: KeyedSubtree(
                key: ValueKey<PlaylistRef?>(selected),
                child: detail,
              ),
            ),
          ),
        ),
      ],
    );
  }
}
