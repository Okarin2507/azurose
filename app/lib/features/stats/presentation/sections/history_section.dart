/// The Stats History tab (UX_SPEC §4.9): the period's recent listens with their source,
/// the per-source imported-listen entries with a remove action, and the latest import
/// report. Removal confirms in the layout's dialog first (§8.3 pattern).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_panel.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

/// The history body for one period's [summary].
class HistorySection extends StatelessWidget {
  const HistorySection({
    required this.summary,
    required this.lastImport,
    required this.onRemoveSource,
    this.allTimeSources,
    super.key,
  });

  final RecapSummary summary;
  final ListenImportDone? lastImport;

  /// All-time per-source counts (the Lifetime summary's sources): the removal
  /// rows and their confirmations name these, because removing a source deletes
  /// its listens from the whole history, not just the selected period. Never
  /// falls back to the selected period's sources while null.
  final List<RecapSourceCount>? allTimeSources;

  /// Asks to remove one source's imported listens (the layout confirms first).
  final ValueChanged<ListenSource> onRemoveSource;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final List<RecapSourceCount> allSources =
        allTimeSources ?? const <RecapSourceCount>[];
    final List<RecapSourceCount> imported = allSources
        .where(
          (RecapSourceCount s) =>
              s.source != ListenSource.local && s.listens > 0,
        )
        .toList(growable: false);
    final int sourceTotal = allSources.fold<int>(
      0,
      (int sum, RecapSourceCount s) => sum + s.listens,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        StatsPanel(
          title: l10n.statsRecentListens,
          child: summary.recent.isEmpty
              ? Text(l10n.statsNoRecentListens)
              : Column(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    for (int i = 0; i < summary.recent.length; i++) ...<Widget>[
                      if (i > 0) const Divider(height: 1),
                      _ListenRow(listen: summary.recent[i]),
                    ],
                  ],
                ),
        ),
        if (imported.isNotEmpty) ...<Widget>[
          const SizedBox(height: 16),
          StatsPanel(
            title: l10n.statsImportedListens,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                for (final RecapSourceCount entry in imported)
                  _ImportedSourceRow(
                    entry: entry,
                    totalListens: sourceTotal > 0
                        ? sourceTotal
                        : summary.listens,
                    onRemove: onRemoveSource,
                  ),
              ],
            ),
          ),
        ],
        if (lastImport != null) ...<Widget>[
          const SizedBox(height: 16),
          StatsPanel(
            title: l10n.statsLastImport,
            child: _ImportReport(done: lastImport!),
          ),
        ],
      ],
    );
  }
}

String _sourceLabel(AppLocalizations l10n, ListenSource source) =>
    switch (source) {
      ListenSource.local => l10n.statsSourceLocal,
      ListenSource.spotify => l10n.statsSourceSpotify,
      ListenSource.appleMusic => l10n.statsSourceAppleMusic,
      ListenSource.lastFm => l10n.statsSourceLastFm,
      ListenSource.listenBrainz => l10n.statsSourceListenBrainz,
      ListenSource.youTubeMusic => l10n.statsSourceYouTubeMusic,
    };

String _when(AppLocalizations l10n, String locale, int tsMs, int nowMs) {
  final int secs = ((nowMs - tsMs) ~/ 1000).clamp(0, 1 << 62);
  if (secs < 60) {
    return l10n.statsJustNow;
  }
  if (secs < 3600) {
    return l10n.statsMinutesAgo(secs ~/ 60);
  }
  if (secs < 86400) {
    return l10n.statsHoursAgo(secs ~/ 3600);
  }
  if (secs < 604800) {
    return l10n.statsDaysAgo(secs ~/ 86400);
  }
  final DateTime at = DateTime.fromMillisecondsSinceEpoch(tsMs);
  return DateFormat.yMMMd(locale).format(at);
}

class _ListenRow extends StatelessWidget {
  const _ListenRow({required this.listen});

  final ListenEntry listen;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final int nowMs = DateTime.now().millisecondsSinceEpoch;
    final Widget source = Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
      decoration: BoxDecoration(
        color: scheme.secondaryContainer,
        borderRadius: BorderRadius.circular(6),
      ),
      child: Text(
        _sourceLabel(l10n, listen.source),
        maxLines: 1,
        overflow: TextOverflow.ellipsis,
        style: text.bodySmall?.copyWith(color: scheme.onSecondaryContainer),
      ),
    );
    final String when = _when(l10n, locale, listen.ts, nowMs);
    if (MediaQuery.sizeOf(context).width < 600) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    listen.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodyLarge?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Flexible(child: source),
              ],
            ),
            const SizedBox(height: 2),
            Text(
              '$when · ${listen.artist}',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ],
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
      child: Row(
        children: <Widget>[
          SizedBox(
            width: 110,
            child: Text(
              when,
              style: text.bodySmall?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ),
          Expanded(
            flex: 3,
            child: Text(
              listen.title,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.bodyLarge?.copyWith(fontWeight: FontWeight.w600),
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            flex: 2,
            child: Text(
              listen.artist,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: text.bodyMedium?.copyWith(color: scheme.onSurfaceVariant),
            ),
          ),
          const SizedBox(width: 12),
          source,
        ],
      ),
    );
  }
}

class _ImportedSourceRow extends StatelessWidget {
  const _ImportedSourceRow({
    required this.entry,
    required this.totalListens,
    required this.onRemove,
  });

  final RecapSourceCount entry;
  final int totalListens;
  final ValueChanged<ListenSource> onRemove;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Text(
              l10n.statsSourceLine(
                _sourceLabel(l10n, entry.source),
                statsThousands(entry.listens, locale),
                totalListens <= 0
                    ? 100
                    : (entry.listens * 100 + totalListens ~/ 2) ~/ totalListens,
              ),
              style: text.bodyMedium,
            ),
          ),
          TextButton(
            onPressed: () => onRemove(entry.source),
            child: Text(l10n.statsClearSourceAction),
          ),
        ],
      ),
    );
  }
}

class _ImportReport extends StatelessWidget {
  const _ImportReport({required this.done});

  final ListenImportDone done;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextStyle muted = text.bodySmall!.copyWith(
      color: scheme.onSurfaceVariant,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        for (final ImportFileReport file in done.files)
          Padding(
            padding: const EdgeInsets.only(bottom: 4),
            child: Text(
              file.error != null
                  ? '${file.name} · ${file.error}'
                  : l10n.statsImportFileLine(
                      file.name,
                      file.format ?? l10n.statsImportFileUnknownFormat,
                      file.listens,
                      file.skipped,
                    ),
              style: file.error == null
                  ? muted
                  : text.bodySmall?.copyWith(color: scheme.error),
            ),
          ),
        Text(
          l10n.statsImportSummary(done.added, done.duplicates, done.matched),
          style: text.bodySmall?.copyWith(fontWeight: FontWeight.w600),
        ),
      ],
    );
  }
}
