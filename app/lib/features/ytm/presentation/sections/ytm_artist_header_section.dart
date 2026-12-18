/// The YouTube Music artist hero header: circular portrait, name, subscribers
/// and description.
library;

import 'package:azurose/features/ytm/presentation/widgets/ytm_artwork.dart';
import 'package:material_ui/material_ui.dart';

/// Hero block of an artist detail page.
class YtmArtistHeaderSection extends StatelessWidget {
  const YtmArtistHeaderSection({
    required this.name,
    required this.description,
    this.subscribers,
    this.artworkUrl,
    super.key,
  });

  final String name;
  final String description;
  final String? subscribers;
  final String? artworkUrl;

  @override
  Widget build(BuildContext context) {
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final ColorScheme scheme = theme.colorScheme;
    final bool compact = MediaQuery.sizeOf(context).width < 600;
    final double size = compact ? 160 : 200;
    final Widget portrait = Card.filled(
      margin: EdgeInsets.zero,
      shape: const CircleBorder(),
      clipBehavior: Clip.antiAlias,
      child: YtmArtwork(
        url: artworkUrl,
        size: size,
        round: true,
        semanticLabel: name,
      ),
    );
    final Widget info = Column(
      crossAxisAlignment: compact
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          name,
          textAlign: compact ? TextAlign.center : TextAlign.start,
          style: compact ? text.headlineSmall : text.headlineMedium,
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
        ),
        if (subscribers != null && subscribers!.trim().isNotEmpty) ...<Widget>[
          const SizedBox(height: 4),
          Text(
            subscribers!,
            style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
        if (description.trim().isNotEmpty) ...<Widget>[
          const SizedBox(height: 8),
          Text(
            description,
            textAlign: compact ? TextAlign.center : TextAlign.start,
            maxLines: 5,
            overflow: TextOverflow.ellipsis,
            style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ],
    );
    return Card.filled(
      margin: EdgeInsets.zero,
      color: scheme.surfaceContainerLow,
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: EdgeInsets.all(compact ? 16 : 24),
        child: compact
            ? Column(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: <Widget>[
                  Center(child: portrait),
                  const SizedBox(height: 16),
                  info,
                ],
              )
            : Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  portrait,
                  const SizedBox(width: 24),
                  Expanded(child: info),
                ],
              ),
      ),
    );
  }
}
