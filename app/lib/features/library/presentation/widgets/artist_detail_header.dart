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
        decodeExtent: size,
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
          final bool compact = constraints.maxWidth < 600;
          final Widget actions = Wrap(
            alignment: compact ? WrapAlignment.center : WrapAlignment.start,
            spacing: 10,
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
            return DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: <Color>[
                    scheme.primaryContainer.withValues(alpha: 0.45),
                    scheme.surface,
                  ],
                ),
              ),
              child: Stack(
                children: <Widget>[
                  Padding(
                    padding: const EdgeInsets.all(16),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.center,
                      children: <Widget>[
                        _picture(180),
                        const SizedBox(height: 16),
                        Text(
                          name,
                          style: text.headlineSmall?.copyWith(
                            fontWeight: FontWeight.w700,
                          ),
                          textAlign: TextAlign.center,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                        ),
                        const SizedBox(height: 4),
                        Text(
                          counts,
                          textAlign: TextAlign.center,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: text.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                        const SizedBox(height: 16),
                        Row(
                          children: <Widget>[
                            Expanded(
                              child: FilledButton.icon(
                                onPressed: playEnabled ? onPlay : null,
                                icon: const Icon(AzuroseIcons.playArrow),
                                label: Text(
                                  l10n.playerPlay,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                            ),
                            const SizedBox(width: 12),
                            Expanded(
                              child: FilledButton.tonalIcon(
                                onPressed: playEnabled ? onShuffle : null,
                                icon: const Icon(AzuroseIcons.shuffle),
                                label: Text(
                                  l10n.playerShuffle,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  if (menu != null) Positioned(top: 0, right: 0, child: menu!),
                ],
              ),
            );
          }
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Padding(
                padding: const EdgeInsets.fromLTRB(24, 16, 24, 16),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    _picture(200),
                    const SizedBox(width: 28),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: <Widget>[
                          Text(
                            name,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: text.headlineMedium?.copyWith(
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                          const SizedBox(height: 6),
                          Text(
                            counts,
                            style: text.bodyMedium?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                          const SizedBox(height: 18),
                          actions,
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              Divider(height: 1, thickness: 1, color: scheme.outlineVariant),
            ],
          );
        },
      ),
    );
  }
}
