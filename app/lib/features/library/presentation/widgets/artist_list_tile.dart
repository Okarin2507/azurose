/// One artist entry: a list row on compact mobile, or a tonal card in the
/// wide-desktop Artists view.
library;

import 'package:azurose/core/actions/action_targets.dart';
import 'package:azurose/core/actions/artist_actions.dart';
import 'package:azurose/core/actions/catalogue_commands.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/azurose_ui.dart';
import 'package:material_ui/material_ui.dart';

/// Artist row or desktop tonal card with circular portrait and catalogue menu.
class ArtistListTile extends StatelessWidget {
  const ArtistListTile({
    required this.artist,
    required this.focusNode,
    required this.menuController,
    required this.commands,
    required this.selected,
    required this.card,
    required this.onOpen,
    super.key,
  });

  final ArtistSummary artist;
  final FocusNode focusNode;
  final ActionMenuController menuController;
  final CatalogueCommands commands;
  final bool selected;
  final bool card;
  final VoidCallback onOpen;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final double portrait = card ? 48 : 40;
    final Widget tile = ListTile(
      focusNode: focusNode,
      visualDensity: card ? VisualDensity.compact : null,
      contentPadding: card
          ? const EdgeInsets.symmetric(horizontal: 12)
          : null,
      leading: ClipOval(
        child: SizedBox(
          width: portrait,
          height: portrait,
          child: CoverImage(
            letter: artist.name,
            semanticLabel: artist.name,
            placeholderIcon: AzuroseIcons.person,
            decodeExtent: portrait,
          ),
        ),
      ),
      title: Text(
        artist.name,
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: card
            ? text.titleSmall?.copyWith(fontWeight: FontWeight.w600)
            : null,
      ),
      subtitle: Text(
        l10n.artistAlbumCount(artist.albumCount),
        maxLines: card ? 1 : null,
        overflow: card ? TextOverflow.ellipsis : null,
        style: card
            ? text.bodySmall?.copyWith(color: scheme.onSurfaceVariant)
            : null,
      ),
      selected: selected,
      trailing: ActionMenuButton(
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
      ),
      onTap: onOpen,
    );
    return GestureDetector(
      onSecondaryTapDown: (TapDownDetails details) =>
          menuController.open(position: details.globalPosition),
      child: card
          ? Card.filled(
              margin: EdgeInsets.zero,
              color: scheme.surfaceContainerLow,
              clipBehavior: Clip.antiAlias,
              child: tile,
            )
          : tile,
    );
  }
}
