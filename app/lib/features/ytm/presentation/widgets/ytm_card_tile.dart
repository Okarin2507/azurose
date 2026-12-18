/// A list row for a YouTube Music album, artist or playlist result.
library;

import 'package:azurose/features/ytm/presentation/widgets/ytm_artwork.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// One album / artist / playlist row.
class YtmCardTile extends StatelessWidget {
  const YtmCardTile({
    required this.artworkUrl,
    required this.title,
    required this.subtitle,
    required this.onTap,
    this.round = false,
    super.key,
  });

  final String? artworkUrl;
  final String title;
  final String subtitle;
  final VoidCallback onTap;
  final bool round;

  @override
  Widget build(BuildContext context) => ListTile(
    onTap: onTap,
    leading: YtmArtwork(
      url: artworkUrl,
      size: 48,
      round: round,
      semanticLabel: title,
    ),
    title: Text(title, maxLines: 1, overflow: TextOverflow.ellipsis),
    subtitle: subtitle.trim().isEmpty
        ? null
        : Text(subtitle, maxLines: 1, overflow: TextOverflow.ellipsis),
    trailing: const Icon(AzuroseIcons.chevronRight),
  );
}
