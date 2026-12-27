/// The Stats header row: title, open-recap button, history-tools menu, and the
/// importing-history progress strip, with 24 dp desktop gutters (16 dp compact).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:material_ui/material_ui.dart';

/// The Stats page header.
class StatsHeaderSection extends StatelessWidget {
  const StatsHeaderSection({
    required this.state,
    required this.compact,
    required this.menuActions,
    required this.onOpenRecap,
    super.key,
  });

  final StatsState state;
  final bool compact;
  final List<UiMenuAction> menuActions;
  final void Function(RecapPeriod period, {required bool fromDue}) onOpenRecap;

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Padding(
          padding: EdgeInsets.fromLTRB(
            compact ? 16 : 24,
            16,
            compact ? 8 : 24,
            8,
          ),
          child: Row(
            children: <Widget>[
              Expanded(
                child: Text(
                  l10n.navStats,
                  style: Theme.of(context).textTheme.headlineSmall
                      ?.copyWith(fontWeight: FontWeight.w600),
                ),
              ),
              if (state.period.canRecap)
                FilledButton.tonal(
                  onPressed: () => onOpenRecap(state.period, fromDue: false),
                  child: Text(l10n.statsOpenRecap),
                ),
              ActionMenuButton(
                tooltip: l10n.actionMoreOptions,
                sections: <UiMenuSection>[UiMenuSection(actions: menuActions)],
              ),
            ],
          ),
        ),
        if (state.importingFile != null)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 24),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                const AzuroseLinearProgress(),
                const SizedBox(height: 4),
                Text(
                  l10n.statsImporting(state.importingFile!),
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                const SizedBox(height: 8),
              ],
            ),
          ),
      ],
    );
  }
}
