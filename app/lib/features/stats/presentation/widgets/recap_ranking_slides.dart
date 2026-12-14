/// The recap story's ranking slides (WP5.7): top tracks, top albums and the
/// month-by-month slide. Poster slides from the summary; scheme roles only (§3.6).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_slides.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:material_ui/material_ui.dart';

class RecapRankingTracksSlide extends StatelessWidget {
  const RecapRankingTracksSlide({
    super.key,
    required this.summary,
    required this.coverByTrackId,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final List<RankedTrack> top = summary.topTracks.take(3).toList();
    return RecapSlideFrame(
      kicker: l10n.statsRecapTopTrackKicker,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          for (int i = 0; i < top.length; i++) ...<Widget>[
            if (i > 0) const SizedBox(height: 14),
            Row(
              children: <Widget>[
                Text(
                  '${i + 1}',
                  style: text.titleMedium?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
                const SizedBox(width: 16),
                SizedBox(
                  width: 44,
                  height: 44,
                  child: CoverImage(
                    path: top[i].id == null ? null : coverByTrackId[top[i].id],
                    letter: top[i].title.isEmpty
                        ? null
                        : top[i].title[0].toUpperCase(),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      Text(
                        top[i].title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.titleMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        top[i].artist,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: text.bodyMedium?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                Text(
                  l10n.statsPlaysLine(
                    top[i].plays,
                    statsListeningDuration(top[i].ms, locale, l10n),
                  ),
                  style: text.bodyMedium,
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

class RecapRankingAlbumsSlide extends StatelessWidget {
  const RecapRankingAlbumsSlide({
    super.key,
    required this.summary,
    required this.coverByTrackId,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final List<RankedAlbum> top = summary.topAlbums.take(3).toList();
    return RecapSlideFrame(
      kicker: l10n.statsRecapTopAlbumsKicker,
      child: Wrap(
        spacing: 20,
        runSpacing: 20,
        children: <Widget>[
          for (final RankedAlbum album in top)
            SizedBox(
              width: 170,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  RecapSlideCoverTile(
                    path: album.id == null ? null : coverByTrackId[album.id],
                    letter: album.title.isEmpty
                        ? ''
                        : album.title[0].toUpperCase(),
                    size: 170,
                  ),
                  const SizedBox(height: 8),
                  Text(
                    album.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.titleSmall?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  Text(
                    album.artist,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  Text(
                    l10n.statsPlaysLine(
                      album.plays,
                      statsListeningDuration(album.ms, locale, l10n),
                    ),
                    style: text.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class RecapMonthsSlide extends StatelessWidget {
  const RecapMonthsSlide({required this.summary, super.key});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final List<String> monthNames = statsMonthNames(locale);
    RecapMonthTop? biggest;
    for (final RecapMonthTop month in summary.monthlyTop) {
      if (biggest == null || month.track.plays > biggest.track.plays) {
        biggest = month;
      }
    }
    final List<RecapMonthTop> months = <RecapMonthTop>[...summary.monthlyTop]
      ..sort((RecapMonthTop a, RecapMonthTop b) => a.month.compareTo(b.month));
    return RecapSlideFrame(
      kicker: l10n.statsRecapMonthByMonthKicker,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (biggest != null)
            RecapSlideBig(
              l10n.statsRecapBiggestMonth(monthNames[biggest.month - 1]),
            ),
          const SizedBox(height: 16),
          for (final RecapMonthTop month in months)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 3),
              child: Row(
                children: <Widget>[
                  SizedBox(
                    width: 56,
                    child: Text(
                      monthNames[month.month - 1],
                      style: text.bodyMedium?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                    ),
                  ),
                  Expanded(
                    child: Text(
                      '${month.track.title} · ${month.track.artist}',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: text.bodyMedium,
                    ),
                  ),
                  Text(
                    l10n.statsPlaysLine(
                      month.track.plays,
                      statsListeningDuration(month.track.ms, locale, l10n),
                    ),
                    style: text.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
