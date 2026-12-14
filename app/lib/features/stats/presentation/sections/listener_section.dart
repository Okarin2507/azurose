/// The Stats listener panels (WP5.7): the derived listener type (persona, busiest
/// day, new artists) and the listen sources segmented bar with its legend.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_panel.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

/// Persona and sources, side by side on wide widths, stacked on narrow ones.
class ListenerSection extends StatelessWidget {
  const ListenerSection({required this.summary, super.key});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final Widget persona = _PersonaPanel(summary: summary);
    final Widget sources = _SourcesPanel(summary: summary);
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (constraints.maxWidth < 760) {
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[persona, const SizedBox(height: 16), sources],
          );
        }
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Expanded(flex: 2, child: persona),
            const SizedBox(width: 16),
            Expanded(flex: 3, child: sources),
          ],
        );
      },
    );
  }
}

(String, String) _personaText(AppLocalizations l10n, Persona persona) =>
    switch (persona) {
      Persona.nightOwl => (
        l10n.statsPersonaNightOwl,
        l10n.statsPersonaNightOwlDescription,
      ),
      Persona.earlyBird => (
        l10n.statsPersonaEarlyBird,
        l10n.statsPersonaEarlyBirdDescription,
      ),
      Persona.loyalist => (
        l10n.statsPersonaLoyalist,
        l10n.statsPersonaLoyalistDescription,
      ),
      Persona.explorer => (
        l10n.statsPersonaExplorer,
        l10n.statsPersonaExplorerDescription,
      ),
      Persona.marathoner => (
        l10n.statsPersonaMarathoner,
        l10n.statsPersonaMarathonerDescription,
      ),
      Persona.eclectic => (
        l10n.statsPersonaEclectic,
        l10n.statsPersonaEclecticDescription,
      ),
    };

class _PersonaPanel extends StatelessWidget {
  const _PersonaPanel({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final (String name, String blurb) = _personaText(l10n, summary.persona);
    final TextStyle muted = text.bodySmall!.copyWith(
      color: scheme.onSurfaceVariant,
    );
    return StatsPanel(
      title: l10n.statsListenerType,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
            decoration: BoxDecoration(
              color: scheme.secondaryContainer,
              borderRadius: BorderRadius.circular(8),
            ),
            child: Text(
              name,
              style: text.bodyMedium?.copyWith(
                fontWeight: FontWeight.w600,
                color: scheme.onSecondaryContainer,
              ),
            ),
          ),
          const SizedBox(height: 10),
          Text(blurb, style: text.bodyMedium),
          if (summary.busiestDay != null) ...<Widget>[
            const SizedBox(height: 4),
            Text(
              l10n.statsBusiestDay(
                DateFormat.MMMd(locale).format(
                  DateTime.fromMillisecondsSinceEpoch(
                    summary.busiestDay!.startMs,
                  ),
                ),
                statsListeningDuration(summary.busiestDay!.ms, locale, l10n),
              ),
              style: muted,
            ),
          ],
          if (summary.newArtists > 0) ...<Widget>[
            const SizedBox(height: 4),
            Text(l10n.statsNewArtists(summary.newArtists), style: muted),
          ],
        ],
      ),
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

class _SourcesPanel extends StatelessWidget {
  const _SourcesPanel({required this.summary});

  final RecapSummary summary;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final TextTheme text = Theme.of(context).textTheme;
    final List<Color> colors = <Color>[
      scheme.primary,
      scheme.secondary,
      scheme.tertiary,
      scheme.error,
      scheme.onSurfaceVariant,
      scheme.outline,
    ];
    final int total = summary.sources.fold<int>(
      0,
      (int sum, RecapSourceCount s) => sum + s.listens,
    );
    if (summary.sources.isEmpty || total == 0) {
      return StatsPanel(
        title: l10n.statsSources,
        child: Text(l10n.statsNoRecentListens),
      );
    }
    return StatsPanel(
      title: l10n.statsSources,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Semantics(
            label: l10n.statsSourcesLabel,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(4),
              child: Row(
                children: <Widget>[
                  for (int i = 0; i < summary.sources.length; i++)
                    Expanded(
                      flex: (summary.sources[i].listens * 1000 ~/ total).clamp(
                        1,
                        1000,
                      ),
                      child: Container(
                        height: 8,
                        color: colors[i % colors.length],
                      ),
                    ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          // One legend row per source (full width): at 200% text a wrapping
          // row of chips overflows instead of ellipsizing (review r1).
          for (int i = 0; i < summary.sources.length; i++) ...<Widget>[
            if (i > 0) const SizedBox(height: 6),
            Row(
              children: <Widget>[
                Container(
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(
                    color: colors[i % colors.length],
                    borderRadius: BorderRadius.circular(2),
                  ),
                ),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    l10n.statsSourceLine(
                      _sourceLabel(l10n, summary.sources[i].source),
                      statsThousands(summary.sources[i].listens, locale),
                      (summary.sources[i].listens * 100 + total ~/ 2) ~/ total,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: text.bodySmall,
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
