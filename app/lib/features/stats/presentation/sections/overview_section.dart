/// The Stats Overview tab (UX_SPEC §4.9): KPI tiles and the activity / clock /
/// weekday charts, then the listener panels and top lists (their own sections).
/// Dumb: it formats the summary it is handed and reports tab/play intents back
/// (§3.8 rule 2).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/sections/listener_section.dart';
import 'package:azurose/features/stats/presentation/sections/top_lists_section.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_bar_chart.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_chart_data.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_panel.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

/// The overview body for one period's [summary].
class OverviewSection extends StatelessWidget {
  const OverviewSection({
    required this.summary,
    required this.coverByTrackId,
    required this.onSeeAll,
    required this.onPlayTrack,
    super.key,
  });

  final RecapSummary summary;
  final Map<String, String?> coverByTrackId;

  /// Opens a full ranked tab.
  final ValueChanged<StatsTab> onSeeAll;

  /// Plays a ranked track by id.
  final ValueChanged<String> onPlayTrack;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        _KpiGrid(summary: summary),
        const SizedBox(height: 16),
        _ActivityPanel(summary: summary),
        const SizedBox(height: 16),
        LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            final Widget clock = _ClockPanel(summary: summary);
            final Widget weekdays = _WeekdaysPanel(summary: summary);
            if (constraints.maxWidth < 760) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[clock, const SizedBox(height: 16), weekdays],
              );
            }
            return Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Expanded(flex: 3, child: clock),
                const SizedBox(width: 16),
                Expanded(flex: 2, child: weekdays),
              ],
            );
          },
        ),
        const SizedBox(height: 16),
        ListenerSection(summary: summary),
        const SizedBox(height: 16),
        TopListsSection(
          summary: summary,
          coverByTrackId: coverByTrackId,
          onSeeAll: onSeeAll,
          onPlayTrack: onPlayTrack,
        ),
      ],
    );
  }
}

class _KpiTile {
  const _KpiTile(this.label, this.value, this.sub);

  final String label;
  final String value;
  final String? sub;
}

class _KpiGrid extends StatelessWidget {
  const _KpiGrid({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final String? delta = statsDeltaChange(
      summary.totalMs,
      summary.prevTotalMs,
    );
    final List<_KpiTile> tiles = <_KpiTile>[
      _KpiTile(
        l10n.statsKpiListenTime,
        statsListeningDuration(summary.totalMs, locale, l10n),
        delta == null ? null : l10n.statsDeltaVsPrevious(delta),
      ),
      _KpiTile(
        l10n.statsKpiPlays,
        statsThousands(summary.listens, locale),
        null,
      ),
      _KpiTile(
        l10n.statsKpiTracks,
        statsThousands(summary.distinctTracks, locale),
        null,
      ),
      _KpiTile(
        l10n.statsKpiArtists,
        statsThousands(summary.distinctArtists, locale),
        null,
      ),
      _KpiTile(
        l10n.statsKpiAlbums,
        statsThousands(summary.distinctAlbums, locale),
        null,
      ),
      _KpiTile(
        l10n.statsKpiActiveDays,
        statsThousands(summary.activeDays, locale),
        summary.longestStreakDays > 1
            ? l10n.statsKpiBestStreak(summary.longestStreakDays)
            : null,
      ),
    ];
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final int columns = constraints.maxWidth >= 1100
            ? 6
            : constraints.maxWidth >= 600
            ? 3
            : 2;
        // Rows of natural-height tiles (review r1 important 8): a fixed
        // aspect ratio clips at narrow widths and 200% text; rows size to
        // their content instead.
        final List<Widget> rows = <Widget>[];
        for (int start = 0; start < tiles.length; start += columns) {
          final List<_KpiTile> chunk = tiles
              .skip(start)
              .take(columns)
              .toList(growable: false);
          if (rows.isNotEmpty) {
            rows.add(const SizedBox(height: 10));
          }
          rows.add(
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  for (int i = 0; i < chunk.length; i++) ...<Widget>[
                    if (i > 0) const SizedBox(width: 10),
                    Expanded(
                      child: Card(
                        margin: EdgeInsets.zero,
                        child: Padding(
                          padding: const EdgeInsets.all(14),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            mainAxisSize: MainAxisSize.min,
                            children: <Widget>[
                              Text(
                                chunk[i].value,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: text.titleLarge?.copyWith(
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                              Text(
                                chunk[i].label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: text.bodyMedium?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                              ),
                              if (chunk[i].sub != null)
                                Text(
                                  chunk[i].sub!,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: text.bodySmall?.copyWith(
                                    color:
                                        chunk[i].label ==
                                            l10n.statsKpiListenTime
                                        ? (statsDeltaIsUp(
                                                summary.totalMs,
                                                summary.prevTotalMs,
                                              )
                                              ? scheme.primary
                                              : scheme.error)
                                        : scheme.onSurfaceVariant,
                                  ),
                                ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: rows,
        );
      },
    );
  }
}

List<String> _monthAbbrs(String locale) => <String>[
  for (int month = 1; month <= 12; month++)
    DateFormat.MMM(locale).format(DateTime(2001, month)),
];

List<String> _weekdayAbbrs(AppLocalizations l10n) => <String>[
  l10n.statsWeekdayMon,
  l10n.statsWeekdayTue,
  l10n.statsWeekdayWed,
  l10n.statsWeekdayThu,
  l10n.statsWeekdayFri,
  l10n.statsWeekdaySat,
  l10n.statsWeekdaySun,
];

class _ActivityPanel extends StatelessWidget {
  const _ActivityPanel({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final StatsGrain grain = statsGrainFor(summary.period);
    final String caption = switch (grain) {
      StatsGrain.week || StatsGrain.day => l10n.statsActivityPerDay,
      StatsGrain.month => l10n.statsActivityPerMonth,
      StatsGrain.year => l10n.statsActivityPerYear,
    };
    final int peak = statsPeakBucket(summary.buckets);
    final String peakText = peak < 0
        ? ''
        : '${DateFormat.yMMMd(locale).format(DateTime.fromMillisecondsSinceEpoch(summary.buckets[peak].startMs))}, '
              '${statsListeningDuration(summary.buckets[peak].ms, locale, l10n)}';
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return StatsPanel(
      title: l10n.statsActivity,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          StatsBarChart(
            values: statsBucketValues(summary.buckets),
            tickLabels: statsBucketTickLabels(
              summary.buckets,
              grain,
              monthAbbrs: _monthAbbrs(locale),
              weekdayAbbrs: _weekdayAbbrs(l10n),
            ),
            semanticsLabel: l10n.statsActivityChartLabel(switch (grain) {
              StatsGrain.week || StatsGrain.day => l10n.statsUnitDay,
              StatsGrain.month => l10n.statsUnitMonth,
              StatsGrain.year => l10n.statsUnitYear,
            }, peakText),
            height: 150,
          ),
          const SizedBox(height: 8),
          Text(
            caption,
            style: Theme.of(context).textTheme.bodySmall
                ?.copyWith(color: scheme.onSurfaceVariant),
          ),
        ],
      ),
    );
  }
}

class _ClockPanel extends StatelessWidget {
  const _ClockPanel({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final int peak = statsPeakSlot(summary.hours);
    return StatsPanel(
      title: l10n.statsWhenYouListen,
      child: StatsBarChart(
        values: summary.hours,
        tickLabels: statsHourTickLabels(),
        semanticsLabel: peak < 0
            ? l10n.statsWhenYouListen
            : l10n.statsClockChartLabel(
                peak.toString().padLeft(2, '0'),
                statsListeningDuration(summary.hours[peak], locale, l10n),
              ),
        height: 110,
      ),
    );
  }
}

class _WeekdaysPanel extends StatelessWidget {
  const _WeekdaysPanel({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final List<String> names = _weekdayAbbrs(l10n);
    final int peak = statsPeakSlot(summary.weekdays);
    return StatsPanel(
      title: l10n.statsWeekdays,
      child: StatsBarChart(
        values: summary.weekdays,
        tickLabels: names,
        semanticsLabel: peak < 0
            ? l10n.statsWeekdays
            : l10n.statsWeekdaysChartLabel(
                names[peak],
                statsListeningDuration(summary.weekdays[peak], locale, l10n),
              ),
        height: 110,
      ),
    );
  }
}
