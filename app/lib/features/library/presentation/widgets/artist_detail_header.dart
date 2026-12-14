/// The artist detail header (UX_SPEC §4.3 S4): picture or letter tile, name,
/// counts, and Play / Shuffle / refresh / overflow actions.
///
/// Dumb: labels and callbacks arrive from the section; the picture path is
/// already resolved (live event wins over the query, GAP-B3). The cover
/// decodes through `CoverImage` at its laid-out size.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

/// Picture, name, counts and transport actions for one artist.
class ArtistDetailHeader extends StatelessWidget {
  const ArtistDetailHeader({
    required this.name,
    required this.albumCount,
    required this.trackCount,
    required this.onPlay,
    required this.onShuffle,
    required this.onRefreshPicture,
    this.picturePath,
    this.playEnabled = false,
    this.menu,
    super.key,
  });

  final String name;
  final int albumCount;
  final int trackCount;
  final String? picturePath;
  final VoidCallback onPlay;
  final VoidCallback onShuffle;
  final VoidCallback onRefreshPicture;
  final bool playEnabled;

  /// The Artist catalogue overflow button, built by the section.
  final Widget? menu;

  Widget _picture() => ClipOval(
    child: SizedBox(
      width: 120,
      height: 120,
      child: CoverImage(
        path: picturePath,
        letter: name,
        semanticLabel: name,
        placeholderIcon: AzuroseIcons.person,
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final String counts =
        '${l10n.artistAlbumCount(albumCount)} · '
        '${l10n.albumTrackCount(trackCount)}';
    final Widget actions = Wrap(
      spacing: 8,
      runSpacing: 8,
      children: <Widget>[
        FilledButton.icon(
          onPressed: playEnabled ? onPlay : null,
          icon: const Icon(AzuroseIcons.playArrow),
          label: Text(l10n.playerPlay),
        ),
        FilledButton.tonalIcon(
          onPressed: playEnabled ? onShuffle : null,
          icon: const Icon(AzuroseIcons.shuffle),
          label: Text(l10n.playerShuffle),
        ),
        IconButton(
          icon: const Icon(AzuroseIcons.person),
          tooltip: l10n.actionRefreshPicture,
          onPressed: onRefreshPicture,
        ),
        ?menu,
      ],
    );
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (constraints.maxWidth < 480) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: <Widget>[
              _picture(),
              const SizedBox(height: 12),
              Text(
                name,
                style: text.headlineSmall,
                textAlign: TextAlign.center,
              ),
              Text(counts),
              const SizedBox(height: 12),
              actions,
            ],
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                _picture(),
                const SizedBox(width: 16),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(name, style: text.headlineSmall),
                      Text(counts),
                    ],
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            actions,
          ],
        );
      },
    );
  }
}
