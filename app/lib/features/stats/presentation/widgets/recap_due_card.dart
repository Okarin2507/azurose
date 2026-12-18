/// The due-recap card at the top of Stats (UX_SPEC §4.9): shown when the engine offered
/// a monthly/yearly recap; "Open recap" starts the story, the close button dismisses it
/// (and marks it seen). Its numbers come from the due period's own summary.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_period_text.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:material_ui/material_ui.dart';

/// The dismissible due-recap card.
class RecapDueCard extends StatelessWidget {
  const RecapDueCard({
    required this.period,
    required this.summary,
    required this.onOpen,
    required this.onDismiss,
    super.key,
  });

  final RecapPeriod period;

  /// The due period's summary; null while its compute is in flight.
  final RecapSummary? summary;
  final VoidCallback onOpen;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String locale = Localizations.localeOf(context).languageCode;
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final RecapSummary? s = summary;
    final String? delta = s == null
        ? null
        : statsDeltaChange(s.totalMs, s.prevTotalMs);
    return Card.filled(
      margin: EdgeInsets.zero,
      clipBehavior: Clip.antiAlias,
      child: Padding(
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    l10n.statsDueRecapTitle(statsPeriodLabel(context, period)),
                    style: text.titleMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                IconButton(
                  tooltip: l10n.statsDismissRecapCard,
                  icon: const Icon(AzuroseIcons.close),
                  onPressed: onDismiss,
                ),
              ],
            ),
            if (s == null)
              Text(
                l10n.statsRecapPreparing,
                style: text.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              )
            else ...<Widget>[
              Text(
                '${statsListeningDuration(s.totalMs, locale, l10n)} · '
                '${statsThousands(s.listens, locale)}',
                style: text.bodyLarge?.copyWith(fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 4),
              Text(
                <String>[
                  if (delta != null) l10n.statsDeltaVsPrevious(delta),
                  if (s.topArtists.isNotEmpty)
                    '${l10n.statsRecapTopArtistKicker}: ${s.topArtists.first.name} · '
                        '${statsListeningDuration(s.topArtists.first.ms, locale, l10n)}',
                  if (s.topTracks.isNotEmpty)
                    '${l10n.statsRecapTopTrackKicker}: ${s.topTracks.first.title} · '
                        '${l10n.statsPlaysLine(s.topTracks.first.plays, statsListeningDuration(s.topTracks.first.ms, locale, l10n))}',
                ].join('\n'),
                style: text.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ],
            const SizedBox(height: 12),
            Align(
              alignment: Alignment.centerLeft,
              child: FilledButton(
                onPressed: onOpen,
                child: Text(l10n.statsOpenRecap),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
