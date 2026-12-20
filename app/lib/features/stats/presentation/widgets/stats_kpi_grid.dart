/// The Stats overview KPI tiles: crisp tonal `Card.filled` cards with muted
/// labels, bold headline values and an optional comparison line, in rows that
/// size to their content at 200 % text and narrow widths.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:material_ui/material_ui.dart';

/// The overview's summary metric cards.
class StatsKpiGrid extends StatelessWidget {
  const StatsKpiGrid({required this.summary, super.key});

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
        final bool compact = constraints.maxWidth < 600;
        final int columns = constraints.maxWidth >= 1100
            ? 6
            : constraints.maxWidth >= 600
            ? 3
            : 2;
        final EdgeInsets tilePadding = compact
            ? const EdgeInsets.fromLTRB(16, 12, 16, 14)
            : const EdgeInsets.fromLTRB(20, 16, 20, 18);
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
            rows.add(const SizedBox(height: 12));
          }
          rows.add(
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  for (int i = 0; i < chunk.length; i++) ...<Widget>[
                    if (i > 0) const SizedBox(width: 12),
                    Expanded(
                      child: Card.filled(
                        margin: EdgeInsets.zero,
                        color: scheme.surfaceContainerLow,
                        child: Padding(
                          padding: tilePadding,
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            mainAxisSize: MainAxisSize.min,
                            children: <Widget>[
                              Text(
                                chunk[i].label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: text.bodySmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                              ),
                              const SizedBox(height: 2),
                              Text(
                                chunk[i].value,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: compact
                                    ? text.headlineSmall
                                    : text.headlineSmall?.copyWith(
                                        fontWeight: FontWeight.w700,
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

class _KpiTile {
  const _KpiTile(this.label, this.value, this.sub);

  final String label;
  final String value;
  final String? sub;
}
