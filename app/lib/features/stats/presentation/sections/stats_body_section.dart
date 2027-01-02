/// The Stats tab body: overview, rankings, history, and the calculating /
/// no-history / history-off / error / period-empty states. The content swaps
/// with a fade + subtle slide when the period or tab changes (instant when
/// animations are disabled).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose_ui/widgets/skeleton_box.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/sections/history_section.dart';
import 'package:azurose/features/stats/presentation/sections/overview_section.dart';
import 'package:azurose/features/stats/presentation/sections/rankings_section.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_progress.dart';
import 'package:azurose_ui/widgets/pane_switcher.dart';
import 'package:material_ui/material_ui.dart';

/// The Stats tab content for the current controller [state].
class StatsBodySection extends StatefulWidget {
  const StatsBodySection({
    required this.state,
    required this.onRetry,
    required this.onTurnOnHistory,
    required this.onImportHistory,
    required this.onSeeAll,
    required this.onPlayTrack,
    required this.onRemoveSource,
    super.key,
  });

  final StatsState state;
  final VoidCallback onRetry;
  final VoidCallback onTurnOnHistory;
  final VoidCallback onImportHistory;
  final ValueChanged<StatsTab> onSeeAll;
  final ValueChanged<String> onPlayTrack;
  final ValueChanged<ListenSource> onRemoveSource;

  @override
  State<StatsBodySection> createState() => _StatsBodySectionState();
}

class _StatsBodySectionState extends State<StatsBodySection> {
  int _direction = 0;

  @override
  void didUpdateWidget(covariant StatsBodySection oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.state.tab != widget.state.tab) {
      _direction = widget.state.tab.index > oldWidget.state.tab.index ? 1 : -1;
    } else if (oldWidget.state.period != widget.state.period) {
      _direction = 0;
    }
  }

  StatsState get state => widget.state;
  VoidCallback get onRetry => widget.onRetry;
  VoidCallback get onTurnOnHistory => widget.onTurnOnHistory;
  VoidCallback get onImportHistory => widget.onImportHistory;
  ValueChanged<StatsTab> get onSeeAll => widget.onSeeAll;
  ValueChanged<String> get onPlayTrack => widget.onPlayTrack;
  ValueChanged<ListenSource> get onRemoveSource => widget.onRemoveSource;

  @override
  Widget build(BuildContext context) => PaneSwitcher(
    expand: false,
    direction: _direction,
    child: KeyedSubtree(
      key: ValueKey<(StatsTab, RecapPeriod)>((
        state.tab,
        state.summary?.period ?? state.period,
      )),
      child: _body(context),
    ),
  );

  Widget _body(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final RecapSummary? summary = state.summary;
    // A summary computed for another period must never pass as this period's
    // data (review r1 important 7): while it mismatches, a compute is either
    // pending (progress line above the stale body) or failed (error state).
    final bool mismatch = summary != null && summary.period != state.period;
    if (state.failed && (summary == null || mismatch)) {
      return StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsErrorTitle,
        body: l10n.statsErrorBody,
        actionLabel: l10n.libraryRetry,
        onAction: onRetry,
      );
    }
    if (state.listeningStatsOn == false && state.hasNoHistory) {
      return StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsHistoryOffTitle,
        body: l10n.statsHistoryOffBody,
        actionLabel: l10n.statsTurnOnHistory,
        onAction: onTurnOnHistory,
      );
    }
    if (state.hasNoHistory && state.totalListens != null) {
      return StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsNoListensTitle,
        body: l10n.statsNoListensBody,
        actionLabel: l10n.settingsImportHistory,
        onAction: onImportHistory,
      );
    }
    if (summary == null) {
      // Initial load (WP5.19a): the calculating line stays, with skeleton
      // tiles/chart below it instead of a blank tab body.
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (state.showProgress) const AzuroseLinearProgress(),
          const SizedBox(height: 12),
          Text(
            l10n.statsCalculating,
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          const SizedBox(height: 16),
          const SkeletonPulseScope(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Expanded(child: SkeletonBox(height: 96)),
                    SizedBox(width: 16),
                    Expanded(child: SkeletonBox(height: 96)),
                    SizedBox(width: 16),
                    Expanded(child: SkeletonBox(height: 96)),
                  ],
                ),
                SizedBox(height: 16),
                SkeletonBox(height: 240),
              ],
            ),
          ),
        ],
      );
    }
    final Widget content;
    if (summary.listens == 0 && state.tab != StatsTab.history) {
      content = Card(
        margin: EdgeInsets.zero,
        color: Theme.of(context).colorScheme.surfaceContainerLow,
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Text(
                l10n.statsNoListensPeriodTitle,
                style: Theme.of(context).textTheme.titleMedium
                    ?.copyWith(fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 8),
              Text(l10n.statsNoListensPeriodBody),
            ],
          ),
        ),
      );
    } else {
      content = switch (state.tab) {
        StatsTab.overview => OverviewSection(
          summary: summary,
          coverByTrackId: state.coverByTrackId,
          onSeeAll: onSeeAll,
          onPlayTrack: onPlayTrack,
        ),
        StatsTab.tracks ||
        StatsTab.artists ||
        StatsTab.albums => RankingsSection(
          tab: state.tab,
          summary: summary,
          coverByTrackId: state.coverByTrackId,
          onPlayTrack: onPlayTrack,
        ),
        StatsTab.history => HistorySection(
          summary: summary,
          lastImport: state.lastImport,
          allTimeSources: state.lifetimeSources,
          onRemoveSource: onRemoveSource,
        ),
      };
    }
    if ((state.pending && mismatch) || state.failed) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (state.pending && mismatch) ...<Widget>[
            const AzuroseLinearProgress(),
            const SizedBox(height: 12),
          ],
          if (state.failed)
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Row(
                children: <Widget>[
                  Expanded(
                    child: Text(
                      l10n.statsErrorTitle,
                      style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: Theme.of(context).colorScheme.error,
                      ),
                    ),
                  ),
                  TextButton(
                    onPressed: onRetry,
                    child: Text(l10n.libraryRetry),
                  ),
                ],
              ),
            ),
          content,
        ],
      );
    }
    return content;
  }
}
