/// The recap route's not-found page (WP5.7): shown for an unrecognised period
/// segment — never a crash, just the way back to Stats.
library;

import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// Shown for an unrecognised recap route segment.
class RecapNotFoundPage extends StatelessWidget {
  const RecapNotFoundPage({super.key});

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Scaffold(
      body: StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsRecapErrorTitle,
        body: l10n.statsRecapErrorBody,
        actionLabel: l10n.navStats,
        onAction: () => context.go(StatsRoutes.stats),
      ),
    );
  }
}
