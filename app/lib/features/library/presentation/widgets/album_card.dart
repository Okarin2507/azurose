/// One album in the grid (UX_SPEC §4.2 S2a, §7.1 Album).
///
/// Covers come from the Rust cover cache as a **file path** and are decoded at a display-sized
/// `cacheWidth`, never as bytes over FFI and never at full resolution (§7.3 rule 3).
///
/// The card is dumb (§3.8 Dart rule 2): the grid tells it what "open" and "play" mean. A card
/// click opens the album's page; the ◉ button plays the album (UX_SPEC §7.1, coordinator decision
/// on I8). No feature outside Library is imported here.
library;

import 'dart:io';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// A filled card with the cover, the album's name and artist, and a play button.
class AlbumCard extends StatelessWidget {
  const AlbumCard({
    required this.album,
    required this.onOpen,
    required this.onPlay,
    super.key,
  });

  final AlbumSummary album;

  /// Card click: open the album detail route.
  final VoidCallback onOpen;

  /// The cover's ▶ button: play this album.
  final VoidCallback onPlay;

  /// Cover decode width in logical pixels; the grid cells are at most this wide.
  static const double _coverExtent = 240;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Card.filled(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: onOpen,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: <Widget>[
                  _Cover(path: album.coverThumbPath),
                  Positioned(
                    right: 8,
                    bottom: 8,
                    child: IconButton.filled(
                      icon: const Icon(AzuroseIcons.playArrow),
                      tooltip: l10n.playerPlay,
                      onPressed: onPlay,
                    ),
                  ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 8, 12, 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    album.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.titleSmall,
                  ),
                  Text(
                    album.artist,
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
    );
  }
}

class _Cover extends StatelessWidget {
  const _Cover({required this.path});

  final String? path;

  @override
  Widget build(BuildContext context) {
    final String? file = path;
    if (file == null) {
      return const _CoverPlaceholder();
    }
    // Only the device-pixel width that will be drawn is decoded; full-size covers cost 10–30 MB.
    final double dpr = MediaQuery.devicePixelRatioOf(context);
    final int cacheWidth = (AlbumCard._coverExtent * dpr).round();
    return Image.file(
      File(file),
      fit: BoxFit.cover,
      cacheWidth: cacheWidth,
      filterQuality: FilterQuality.low,
      errorBuilder: (BuildContext context, Object error, StackTrace? stack) =>
          const _CoverPlaceholder(),
    );
  }
}

class _CoverPlaceholder extends StatelessWidget {
  const _CoverPlaceholder();

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return ColoredBox(
      color: scheme.surfaceContainerHighest,
      child: Center(
        child: Icon(
          AzuroseIcons.album,
          size: 48,
          color: scheme.onSurfaceVariant,
        ),
      ),
    );
  }
}
