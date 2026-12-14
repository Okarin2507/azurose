/// The Stats destination frame (UX_SPEC §4.9 S14, §8.1): header with the recap action and
/// the history-tools menu, the one time control, the five tabs, and the §8 states —
/// calculating, no listens yet, history off, error, period-empty — above the tab body.
///
/// Dumb (§3.8 rule 2): every intent goes to `StatsController`; dialogs in
/// `widgets/stats_dialogs.dart` return answers the layout forwards.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/util/skeleton_box.dart';
import 'package:azurose/core/util/state_message.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/sections/history_section.dart';
import 'package:azurose/features/stats/presentation/sections/overview_section.dart';
import 'package:azurose/features/stats/presentation/sections/rankings_section.dart';
import 'package:azurose/features/stats/presentation/widgets/history_off_banner.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_due_card.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_period_control.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_dialogs.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

/// The adaptive Stats frame.
class StatsLayout extends ConsumerStatefulWidget {
  const StatsLayout({super.key});

  @override
  ConsumerState<StatsLayout> createState() => _StatsLayoutState();
}

class _StatsLayoutState extends ConsumerState<StatsLayout>
    with SingleTickerProviderStateMixin {
  late final TabController _tabs;

  @override
  void initState() {
    super.initState();
    _tabs = TabController(
      length: StatsTab.values.length,
      initialIndex: ref.read(statsControllerProvider).tab.index,
      vsync: this,
    );
    _tabs.addListener(_onTabChanged);
  }

  @override
  void dispose() {
    _tabs.removeListener(_onTabChanged);
    _tabs.dispose();
    super.dispose();
  }

  void _onTabChanged() {
    if (!_tabs.indexIsChanging) {
      ref
          .read(statsControllerProvider.notifier)
          .setTab(StatsTab.values[_tabs.index]);
    }
  }

  StatsController get _controller => ref.read(statsControllerProvider.notifier);

  void _snack(String message) {
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(message)));
  }

  Future<void> _importHistory() async {
    final String? path = await showStatsImportDialog(context);
    if (path == null || path.isEmpty || !mounted) {
      return;
    }
    final bool ok = await _controller.importHistory(<String>[path]);
    if (!ok && mounted) {
      _snack(AppLocalizations.of(context).statsActionFailed);
    }
  }

  Future<void> _exportHistory() async {
    final ({String path, bool csv})? picked = await showStatsExportDialog(
      context,
    );
    if (picked == null || !mounted) {
      return;
    }
    final bool ok = await _controller.exportHistory(
      picked.path,
      csv: picked.csv,
    );
    if (!ok && mounted) {
      _snack(AppLocalizations.of(context).statsActionFailed);
    }
  }

  Future<void> _clearHistory(int count) async {
    final bool confirmed = await showStatsClearDialog(context, count: count);
    if (!confirmed || !mounted) {
      return;
    }
    final bool ok = await _controller.clearHistory();
    if (!ok && mounted) {
      _snack(AppLocalizations.of(context).statsActionFailed);
    }
  }

  Future<void> _removeSource(ListenSource source) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final String label = switch (source) {
      ListenSource.local => l10n.statsSourceLocal,
      ListenSource.spotify => l10n.statsSourceSpotify,
      ListenSource.appleMusic => l10n.statsSourceAppleMusic,
      ListenSource.lastFm => l10n.statsSourceLastFm,
      ListenSource.listenBrainz => l10n.statsSourceListenBrainz,
      ListenSource.youTubeMusic => l10n.statsSourceYouTubeMusic,
    };
    // The confirmation names the ALL-TIME count for this source: removing it
    // deletes from the whole history, not just the selected period. Never fall
    // back to the selected period's counts when lifetimeSources is still null.
    final List<RecapSourceCount>? lifetime = ref
        .read(statsControllerProvider)
        .lifetimeSources;
    int? count;
    if (lifetime != null) {
      for (final RecapSourceCount entry in lifetime) {
        if (entry.source == source) {
          count = entry.listens;
          break;
        }
      }
    }
    final bool confirmed = await showStatsClearSourceDialog(
      context,
      sourceLabel: label,
      count: count,
    );
    if (!confirmed || !mounted) {
      return;
    }
    final bool ok = await _controller.clearSource(source);
    if (!ok && mounted) {
      _snack(AppLocalizations.of(context).statsActionFailed);
    }
  }

  Future<void> _turnOnHistory() async {
    final bool ok = await _controller.turnOnHistory();
    if (!ok && mounted) {
      _snack(AppLocalizations.of(context).statsTurnOnFailed);
    }
  }

  void _openRecap(RecapPeriod period, {required bool fromDue}) {
    context.push(StatsRoutes.recapFor(period, fromDue: fromDue));
  }

  @override
  Widget build(BuildContext context) {
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<StatsState>(statsControllerProvider, (
      StatsState? previous,
      StatsState next,
    ) {
      if (_tabs.index != next.tab.index) {
        _tabs.index = next.tab.index;
      }
    });
    final StatsState state = ref.watch(statsControllerProvider);
    final double width = MediaQuery.sizeOf(context).width;
    final bool compact = width < 600;

    final List<UiMenuAction> menuActions = <UiMenuAction>[
      if (state.recapDue != null)
        UiMenuAction(
          label: l10n.statsOpenRecap,
          onSelected: () => _openRecap(state.recapDue!, fromDue: true),
        ),
      UiMenuAction(
        label: l10n.settingsImportHistory,
        onSelected: () => unawaited(_importHistory()),
      ),
      UiMenuAction(
        label: l10n.settingsExportHistory,
        onSelected: () => unawaited(_exportHistory()),
      ),
      UiMenuAction(
        label: l10n.settingsClearHistory,
        enabled: (state.totalListens ?? 0) > 0,
        onSelected: () => unawaited(_clearHistory(state.totalListens ?? 0)),
      ),
    ];

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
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
                  onPressed: () => _openRecap(state.period, fromDue: false),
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
                const LinearProgressIndicator(),
                const SizedBox(height: 4),
                Text(
                  l10n.statsImporting(state.importingFile!),
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                const SizedBox(height: 8),
              ],
            ),
          ),
        Expanded(
          child: SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              compact ? 16 : 24,
              8,
              compact ? 16 : 24,
              24,
            ),
            child: Align(
              alignment: Alignment.topCenter,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 1440),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    if (state.recapDue != null) ...<Widget>[
                      RecapDueCard(
                        period: state.recapDue!,
                        summary: state.dueSummary,
                        onOpen: () =>
                            _openRecap(state.recapDue!, fromDue: true),
                        onDismiss: () => unawaited(_controller.dismissDue()),
                      ),
                      const SizedBox(height: 16),
                    ],
                    if (state.listeningStatsOn == false &&
                        !state.hasNoHistory) ...<Widget>[
                      HistoryOffBanner(
                        onTurnOn: () => unawaited(_turnOnHistory()),
                      ),
                      const SizedBox(height: 16),
                    ],
                    StatsPeriodControl(state: state),
                    const SizedBox(height: 8),
                    TabBar(
                      controller: _tabs,
                      isScrollable: compact,
                      tabAlignment: compact
                          ? TabAlignment.start
                          : TabAlignment.fill,
                      tabs: <Widget>[
                        Tab(text: l10n.statsTabOverview),
                        Tab(text: l10n.statsTabTracks),
                        Tab(text: l10n.statsTabArtists),
                        Tab(text: l10n.statsTabAlbums),
                        Tab(text: l10n.statsTabHistory),
                      ],
                    ),
                    const SizedBox(height: 16),
                    _body(state),
                  ],
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _body(StatsState state) {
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
        onAction: () => unawaited(_controller.retry()),
      );
    }
    if (state.listeningStatsOn == false && state.hasNoHistory) {
      return StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsHistoryOffTitle,
        body: l10n.statsHistoryOffBody,
        actionLabel: l10n.statsTurnOnHistory,
        onAction: () => unawaited(_turnOnHistory()),
      );
    }
    if (state.hasNoHistory && state.totalListens != null) {
      return StateMessage(
        icon: AzuroseIcons.history,
        title: l10n.statsNoListensTitle,
        body: l10n.statsNoListensBody,
        actionLabel: l10n.settingsImportHistory,
        onAction: () => unawaited(_importHistory()),
      );
    }
    if (summary == null) {
      // Initial load (WP5.19a): the calculating line stays, with skeleton
      // tiles/chart below it instead of a blank tab body.
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (state.showProgress) const LinearProgressIndicator(),
          const SizedBox(height: 12),
          Text(
            l10n.statsCalculating,
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          const SizedBox(height: 16),
          const Row(
            children: <Widget>[
              Expanded(child: SkeletonBox(height: 96)),
              SizedBox(width: 16),
              Expanded(child: SkeletonBox(height: 96)),
              SizedBox(width: 16),
              Expanded(child: SkeletonBox(height: 96)),
            ],
          ),
          const SizedBox(height: 16),
          const SkeletonBox(height: 240),
        ],
      );
    }
    final Widget content;
    if (summary.listens == 0 && state.tab != StatsTab.history) {
      content = Card(
        margin: EdgeInsets.zero,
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
          onSeeAll: _controller.setTab,
          onPlayTrack: (String id) => unawaited(_controller.playTrack(id)),
        ),
        StatsTab.tracks ||
        StatsTab.artists ||
        StatsTab.albums => RankingsSection(
          tab: state.tab,
          summary: summary,
          coverByTrackId: state.coverByTrackId,
          onPlayTrack: (String id) => unawaited(_controller.playTrack(id)),
        ),
        StatsTab.history => HistorySection(
          summary: summary,
          lastImport: state.lastImport,
          allTimeSources: state.lifetimeSources,
          onRemoveSource: (ListenSource source) =>
              unawaited(_removeSource(source)),
        ),
      };
    }
    if ((state.pending && mismatch) || state.failed) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (state.pending && mismatch) ...<Widget>[
            const LinearProgressIndicator(),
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
                    onPressed: () => unawaited(_controller.retry()),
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
