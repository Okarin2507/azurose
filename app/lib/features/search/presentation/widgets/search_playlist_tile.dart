/// One playlist hit (UX_SPEC §4.5); delegates layout & keys to [SearchListHitTile].
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/actions/playlist_actions.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/search/presentation/widgets/search_list_hit_tile.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// A playlist search hit.
class SearchPlaylistTile extends ConsumerWidget {
  const SearchPlaylistTile({
    required this.playlist,
    required this.subtitle,
    required this.focusNode,
    required this.menuController,
    required this.isSelected,
    required this.onOpen,
    required this.onPlay,
    required this.onQueue,
    required this.onPlayNext,
    super.key,
  });

  final PlaylistHit playlist;

  /// Track count, or null for a smart playlist (no count is carried).
  final String? subtitle;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final bool isSelected;

  /// Opens S6 (a tap, Space, Alt+Enter, or the menu's Open).
  final VoidCallback onOpen;
  final VoidCallback onPlay;
  final VoidCallback onQueue;
  final VoidCallback onPlayNext;

  @override
  Widget build(BuildContext context, WidgetRef ref) => SearchListHitTile(
    leading: SizedBox(
      width: 40,
      height: 40,
      child: CoverImage(
        path: playlist.coverPath,
        letter: playlist.name,
        semanticLabel: playlist.name,
        placeholderIcon: AzuroseIcons.queueMusic,
        decodeExtent: 40,
      ),
    ),
    title: playlist.name,
    subtitle: subtitle,
    focusNode: focusNode,
    menuController: menuController,
    isSelected: isSelected,
    onOpen: onOpen,
    onPlay: onPlay,
    onQueue: onQueue,
    onPlayNext: onPlayNext,
    menuSectionsBuilder: (AppLocalizations l10n) => PlaylistActions.menu(
      ref.read(catalogueCommandsProvider),
      l10n,
      PlaylistTarget(
        name: playlist.name,
        kind: playlist.smart ? PlaylistKind.smart : PlaylistKind.custom,
        playlistId: playlist.id,
        onOpen: onOpen,
      ),
    ),
  );
}
