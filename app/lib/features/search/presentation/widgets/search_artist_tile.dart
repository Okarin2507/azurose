/// One artist hit (UX_SPEC §4.5); delegates layout & keys to [SearchListHitTile].
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/search/presentation/widgets/search_list_hit_tile.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// An artist search hit.
class SearchArtistTile extends ConsumerWidget {
  const SearchArtistTile({
    required this.artist,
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

  final ArtistSummary artist;

  /// Album count, already localised.
  final String subtitle;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final bool isSelected;

  /// Opens S4 (a tap, Space, Alt+Enter, or the menu's Open).
  final VoidCallback onOpen;
  final VoidCallback onPlay;
  final VoidCallback onQueue;
  final VoidCallback onPlayNext;

  @override
  Widget build(BuildContext context, WidgetRef ref) => SearchListHitTile(
    leading: ClipOval(
      child: SizedBox(
        width: 40,
        height: 40,
        child: CoverImage(
          letter: artist.name,
          semanticLabel: artist.name,
          placeholderIcon: AzuroseIcons.person,
          decodeExtent: 40,
        ),
      ),
    ),
    title: artist.name,
    subtitle: subtitle,
    focusNode: focusNode,
    menuController: menuController,
    isSelected: isSelected,
    onOpen: onOpen,
    onPlay: onPlay,
    onQueue: onQueue,
    onPlayNext: onPlayNext,
    menuSectionsBuilder: (AppLocalizations l10n) => ArtistActions.menu(
      ref.read(catalogueCommandsProvider),
      l10n,
      ArtistTarget(
        name: artist.name,
        artistKey: artist.key,
        trackCount: artist.trackCount,
        onOpen: onOpen,
      ),
    ),
  );
}
