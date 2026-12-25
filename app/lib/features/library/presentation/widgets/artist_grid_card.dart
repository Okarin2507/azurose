/// One artist card for the desktop iced-style Artists grid
/// (`legacy/desktop-iced/src/features/library/cards.rs::artists_grid`).
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/artist_picture_controller.dart';
import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// A desktop grid card with artist picture, name, and album · track caption.
class ArtistGridCard extends ConsumerWidget {
  const ArtistGridCard({
    required this.artist,
    required this.focusNode,
    required this.menuController,
    required this.commands,
    required this.coverDecodeExtent,
    required this.onOpen,
    super.key,
  });

  final ArtistSummary artist;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final CatalogueCommands commands;
  final double coverDecodeExtent;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ArtistPicture? picture = ref
        .watch(artistPictureProvider(artist.key))
        .value;
    final ArtistPictureChanged? live = ref.watch(
      projectionProvider.select(
        (ProjectionState s) => s.artistPictureChanged?.artistKey == artist.key
            ? s.artistPictureChanged
            : null,
      ),
    );
    final String? picturePath = live?.path ?? picture?.path;
    final String caption =
        '${l10n.artistAlbumCount(artist.albumCount)} · '
        '${l10n.albumTrackCount(artist.trackCount)}';
    final Widget menu = ActionMenuButton(
      controller: menuController,
      tooltip: l10n.actionMoreOptions,
      sectionsBuilder: () => ArtistActions.menu(
        commands,
        l10n,
        ArtistTarget(
          name: artist.name,
          artistKey: artist.key,
          trackCount: artist.trackCount,
          onOpen: onOpen,
        ),
      ),
    );
    return AlbumCard(
      title: artist.name,
      subtitle: caption,
      coverPath: picturePath,
      coverSemanticLabel: artist.name,
      coverDecodeExtent: coverDecodeExtent,
      coverOverride: CoverImage(
        path: picturePath,
        semanticLabel: artist.name,
        placeholderIcon: AzuroseIcons.person,
        decodeExtent: coverDecodeExtent,
      ),
      focusNode: focusNode,
      menuController: menuController,
      menu: menu,
      onOpen: onOpen,
    );
  }
}
