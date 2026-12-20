/// A YouTube Music shelf card: filled M3 `Card` with cover, title and subtitle.
library;

import 'package:azurose/features/ytm/presentation/widgets/ytm_artwork.dart';
import 'package:material_ui/material_ui.dart';

/// One card in a Home / Explore / library shelf.
class YtmShelfCard extends StatelessWidget {
  const YtmShelfCard({
    required this.width,
    required this.artworkUrl,
    required this.title,
    required this.subtitle,
    required this.onTap,
    this.round = false,
    super.key,
  });

  final double width;
  final String? artworkUrl;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  /// Artists use a circular portrait.
  final bool round;

  @override
  Widget build(BuildContext context) {
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    return SizedBox(
      width: width,
      child: Card.filled(
        margin: EdgeInsets.zero,
        color: scheme.surfaceContainerLow,
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              AspectRatio(
                aspectRatio: 1,
                child: YtmArtwork(
                  url: artworkUrl,
                  size: width,
                  round: round,
                  semanticLabel: title,
                ),
              ),
              Padding(
                padding: EdgeInsets.fromLTRB(12, compact ? 8 : 10, 12, 12),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      title,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: compact
                          ? text.titleSmall
                          : text.titleSmall?.copyWith(
                              fontWeight: FontWeight.w600,
                            ),
                    ),
                    if (subtitle.trim().isNotEmpty)
                      Text(
                        subtitle,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
