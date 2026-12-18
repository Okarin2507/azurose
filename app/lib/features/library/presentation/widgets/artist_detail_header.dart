/// The artist detail hero header (UX_SPEC §4.3 S4, iced 1.0 detail
/// proportions): circular artist picture, name, album/track counts, and the
/// Play / Shuffle / Change picture / refresh / overflow actions.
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
    this.onChangePicture,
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

  /// Opens the picture picker (GAP-B3); null hides the labelled button.
  final VoidCallback? onChangePicture;
  final bool playEnabled;

  /// The Artist catalogue overflow button, built by the section.
  final Widget? menu;

  Widget _picture(double size) => ClipOval(
    child: SizedBox.square(
      dimension: size,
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
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final ColorScheme scheme = theme.colorScheme;
    final String counts =
        '${l10n.artistAlbumCount(albumCount)} · '
        '${l10n.albumTrackCount(trackCount)}';
    return Card.filled(
      margin: EdgeInsets.zero,
      color: scheme.surfaceContainerLow,
      clipBehavior: Clip.antiAlias,
      child: LayoutBuilder(
        builder: (BuildContext context, BoxConstraints constraints) {
          final bool compact = constraints.maxWidth < 480;
          final Widget actions = Wrap(
            alignment: compact ? WrapAlignment.center : WrapAlignment.start,
            spacing: 8,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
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
              if (!compact && onChangePicture != null)
                OutlinedButton.icon(
                  onPressed: onChangePicture,
                  icon: const Icon(AzuroseIcons.person),
                  label: Text(l10n.actionChangePicture),
                ),
              if (!compact)
                IconButton(
                  tooltip: l10n.actionRefreshPicture,
                  icon: const Icon(AzuroseIcons.person),
                  onPressed: onRefreshPicture,
                ),
              ?menu,
            ],
          );
          if (compact) {
            return Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: <Widget>[
                  _picture(120),
                  const SizedBox(height: 12),
                  Text(
                    name,
                    style: text.headlineSmall,
                    textAlign: TextAlign.center,
                  ),
                  const SizedBox(height: 4),
                  Text(
                    counts,
                    textAlign: TextAlign.center,
                    style: text.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 12),
                  actions,
                ],
              ),
            );
          }
          return Padding(
            padding: const EdgeInsets.all(24),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                _picture(160),
                const SizedBox(width: 28),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(name, style: text.headlineMedium),
                      const SizedBox(height: 4),
                      Text(
                        counts,
                        style: text.bodyMedium?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                      const SizedBox(height: 16),
                      actions,
                    ],
                  ),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}
