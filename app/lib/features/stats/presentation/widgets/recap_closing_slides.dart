/// The recap story's closing slides (WP5.7): activity and clock charts, habits
/// tiles and the summary slide. Charts reuse the Stats `CustomPainter`.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_slides.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_bar_chart.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_chart_data.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_period_text.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

class RecapActivitySlide extends StatelessWidget {
  const RecapActivitySlide({required this.summary, super.key});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final StatsGrain grain = statsGrainFor(summary.period);
    final int peak = statsPeakBucket(summary.buckets);
    return RecapSlideFrame(
      kicker: l10n.statsActivity,
      child: StatsBarChart(
        values: statsBucketValues(summary.buckets),
        tickLabels: statsBucketTickLabels(
          summary.buckets,
          grain,
          monthAbbrs: <String>[
            for (int month = 1; month <= 12; month++)
              DateFormat.MMM(locale).format(DateTime(2001, month)),
          ],
          weekdayAbbrs: <String>[
            l10n.statsWeekdayMon,
            l10n.statsWeekdayTue,
            l10n.statsWeekdayWed,
            l10n.statsWeekdayThu,
            l10n.statsWeekdayFri,
            l10n.statsWeekdaySat,
            l10n.statsWeekdaySun,
          ],
        ),
        semanticsLabel: peak < 0
            ? l10n.statsActivity
            : l10n.statsActivityChartLabel(
                switch (grain) {
                  StatsGrain.week || StatsGrain.day => l10n.statsUnitDay,
                  StatsGrain.month => l10n.statsUnitMonth,
                  StatsGrain.year => l10n.statsUnitYear,
                },
                '${statsShortDate(context, summary.buckets[peak].startMs)}, '
                '${statsListeningDuration(summary.buckets[peak].ms, locale, l10n)}',
              ),
        height: 180,
      ),
    );
  }
}

class RecapClockSlide extends StatelessWidget {
  const RecapClockSlide({required this.summary, super.key});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final int peak = statsPeakSlot(summary.hours);
    return RecapSlideFrame(
      kicker: l10n.statsRecapClockKicker,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (peak >= 0)
            Text(
              l10n.statsRecapClockBody(peak.toString().padLeft(2, '0')),
              style: Theme.of(context).textTheme.titleMedium,
            ),
          const SizedBox(height: 16),
          StatsBarChart(
            values: summary.hours,
            tickLabels: statsHourTickLabels(),
            semanticsLabel: peak < 0
                ? l10n.statsRecapClockKicker
                : l10n.statsClockChartLabel(
                    peak.toString().padLeft(2, '0'),
                    statsListeningDuration(summary.hours[peak], locale, l10n),
                  ),
            height: 160,
          ),
        ],
      ),
    );
  }
}

List<(String, String)> _habitTileValues(
  RecapSummary summary,
  AppLocalizations l10n,
  String locale,
) {
  final List<(String, String)> tiles = <(String, String)>[];
  final RecapBucket? busiest = summary.busiestDay;
  if (busiest != null && busiest.ms > 0) {
    tiles.add((
      DateFormat.MMMd(locale)
          .format(DateTime.fromMillisecondsSinceEpoch(busiest.startMs)),
      l10n.statsHabitBusiestDay(
        statsListeningDuration(busiest.ms, locale, l10n),
      ),
    ));
  }
  if (summary.longestStreakDays > 0) {
    tiles.add((
      statsThousands(summary.longestStreakDays, locale),
      l10n.statsHabitLongestStreak,
    ));
  }
  if (summary.activeDays > 0) {
    tiles.add((
      statsThousands(summary.activeDays, locale),
      l10n.statsHabitDaysWithMusic,
    ));
  }
  if (summary.newArtists > 0) {
    tiles.add((
      statsThousands(summary.newArtists, locale),
      l10n.statsHabitNewArtists,
    ));
  }
  return tiles;
}

class RecapHabitsSlide extends StatelessWidget {
  const RecapHabitsSlide({required this.summary, super.key});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final List<(String, String)> tiles = _habitTileValues(
      summary,
      l10n,
      locale,
    );
    return RecapSlideFrame(
      kicker: l10n.statsRecapHabitsKicker,
      child: Wrap(
        spacing: 16,
        runSpacing: 16,
        children: <Widget>[
          for (final (String value, String label) in tiles)
            Card(
              margin: EdgeInsets.zero,
              child: SizedBox(
                width: 220,
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      Text(
                        value,
                        style: text.titleLarge?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        label,
                        style: text.bodyMedium?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class RecapSummarySlide extends StatelessWidget {
  const RecapSummarySlide({required this.summary, super.key});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final String periodLabel = summary.period == null
        ? ''
        : statsPeriodLabel(context, summary.period!);
    final TextStyle muted = text.bodyMedium!.copyWith(
      color: scheme.onSurfaceVariant,
    );
    return RecapSlideFrame(
      kicker: l10n.statsRecapInReview(periodLabel),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          RecapSlideBig(statsListeningDuration(summary.totalMs, locale, l10n)),
          const SizedBox(height: 8),
          Text(
            l10n.statsPlaysLine(
              summary.listens,
              statsListeningDuration(summary.totalMs, locale, l10n),
            ),
            style: text.bodyLarge,
          ),
          if (summary.topArtists.isNotEmpty) ...<Widget>[
            const SizedBox(height: 16),
            Text(l10n.statsTopArtists, style: muted),
            Text(
              summary.topArtists
                  .take(3)
                  .map((RankedArtist a) => a.name)
                  .join(', '),
              style: text.bodyLarge,
            ),
          ],
          if (summary.topTracks.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            Text(l10n.statsTopTracks, style: muted),
            Text(
              summary.topTracks
                  .take(3)
                  .map((RankedTrack t) => t.title)
                  .join(', '),
              style: text.bodyLarge,
            ),
          ],
        ],
      ),
    );
  }
}
