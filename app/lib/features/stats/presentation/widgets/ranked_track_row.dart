/// One ranked track row (WP5.7, aligned to iced 1.0's ranked rows): 40 dp rank
/// cell, 44 dp cover, title/artist and a fixed-width plays/duration block.
/// Tapping (or Enter/Space when focused) plays the track; imported listens with
/// no library id are display-only.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

/// A top-track row.
class RankedTrackRow extends StatelessWidget {
  const RankedTrackRow({
    required this.rank,
    required this.track,
    this.coverPath,
    this.onPlay,
    super.key,
  });

  /// Zero-based rank in its list.
  final int rank;
  final RankedTrack track;
  final String? coverPath;

  /// Plays this track; null when it maps to no library track.
  final VoidCallback? onPlay;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final ThemeData theme = Theme.of(context);
    final TextTheme text = theme.textTheme;
    final ColorScheme scheme = theme.colorScheme;
    final String sub = track.album.isEmpty
        ? track.artist
        : '${track.artist} · ${track.album}';
    return InkWell(
      onTap: track.id == null ? null : onPlay,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
        child: Row(
          children: <Widget>[
            SizedBox(
              width: 40,
              child: Text(
                '${rank + 1}'.padLeft(2, '0'),
                textAlign: TextAlign.center,
                style: text.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ),
            SizedBox.square(
              dimension: 44,
              child: Card.filled(
                margin: EdgeInsets.zero,
                clipBehavior: Clip.antiAlias,
                child: CoverImage(
                  path: coverPath,
                  decodeExtent: 44,
                  letter: track.title.isEmpty
                      ? null
                      : track.title[0].toUpperCase(),
                ),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    track.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodyMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  Text(
                    sub,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 12),
            ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 96, maxWidth: 144),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.end,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    statsThousands(track.plays, locale),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodyMedium,
                  ),
                  Text(
                    statsListeningDuration(track.ms, locale, l10n),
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
