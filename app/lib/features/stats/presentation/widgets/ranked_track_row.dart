/// One ranked track row (WP5.7): rank, cover, title/artist and plays, on a `ListTile`
/// surface. Tapping (or Enter/Space when focused) plays the track; imported listens with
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
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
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
              width: 32,
              child: Text(
                '${rank + 1}',
                style: text.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ),
            SizedBox(
              width: 44,
              height: 44,
              child: CoverImage(
                path: coverPath,
                letter: track.title.isEmpty
                    ? null
                    : track.title[0].toUpperCase(),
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
                    style: text.bodyLarge?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  Text(
                    sub,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 12),
            Column(
              crossAxisAlignment: CrossAxisAlignment.end,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(
                  statsThousands(track.plays, locale),
                  style: text.bodyLarge?.copyWith(fontWeight: FontWeight.w600),
                ),
                Text(
                  statsListeningDuration(track.ms, locale, l10n),
                  style: text.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
