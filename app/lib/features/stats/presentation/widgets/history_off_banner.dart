/// The Stats history-off banner (UX_SPEC §8.1): shown above the still-visible
/// stats while listening history is off, with the turn-on action.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:material_ui/material_ui.dart';

class HistoryOffBanner extends StatelessWidget {
  const HistoryOffBanner({required this.onTurnOn, super.key});

  final VoidCallback onTurnOn;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final TextTheme text = Theme.of(context).textTheme;
    final ColorScheme scheme = Theme.of(context).colorScheme;
    return Card(
      margin: EdgeInsets.zero,
      color: scheme.tertiaryContainer,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Row(
          children: <Widget>[
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(
                    l10n.statsHistoryOffTitle,
                    style: text.bodyMedium?.copyWith(
                      fontWeight: FontWeight.w600,
                      color: scheme.onTertiaryContainer,
                    ),
                  ),
                  Text(
                    l10n.statsHistoryOffBody,
                    style: text.bodySmall?.copyWith(
                      color: scheme.onTertiaryContainer,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 12),
            FilledButton(
              onPressed: onTurnOn,
              child: Text(l10n.statsTurnOnHistory),
            ),
          ],
        ),
      ),
    );
  }
}
