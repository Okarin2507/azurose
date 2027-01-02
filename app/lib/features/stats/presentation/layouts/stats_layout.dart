/// The Stats destination frame (UX_SPEC §4.9 S14, §8.1): header with the recap action and
/// the history-tools menu, the one time control, the five tabs, and the §8 states —
/// calculating, no listens yet, history off, error, period-empty — above the tab body.
///
/// Dumb (§3.8 rule 2): every intent goes to `StatsController`; dialogs in
/// `widgets/stats_dialogs.dart` return answers the layout forwards.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/background_jobs_controller.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/application/stats_picker_controller.dart';
import 'package:azurose/features/stats/presentation/sections/stats_body_section.dart';
import 'package:azurose/features/stats/presentation/sections/stats_header_section.dart';
import 'package:azurose/features/stats/presentation/widgets/history_off_banner.dart';
import 'package:azurose/features/stats/presentation/widgets/recap_due_card.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_period_control.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_dialogs.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_format.dart';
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
    with TickerProviderStateMixin {
  TabController? _tabs;
  Duration? _tabDuration;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final Duration next = MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : kTabScrollDuration;
    if (_tabs != null && next == _tabDuration) {
      return;
    }
    _tabDuration = next;
    final int index =
        _tabs?.index ?? ref.read(statsControllerProvider).tab.index;
    _tabs?.removeListener(_onTabChanged);
    _tabs?.dispose();
    _tabs = TabController(
      length: StatsTab.values.length,
      initialIndex: index,
      vsync: this,
      animationDuration: next,
    )..addListener(_onTabChanged);
  }

  @override
  void dispose() {
    _tabs?.removeListener(_onTabChanged);
    _tabs?.dispose();
    super.dispose();
  }

  void _onTabChanged() {
    final TabController? tabs = _tabs;
    if (tabs != null && !tabs.indexIsChanging) {
      ref
          .read(statsControllerProvider.notifier)
          .setTab(StatsTab.values[tabs.index]);
    }
  }

  StatsController get _controller => ref.read(statsControllerProvider.notifier);

  void _snack(String message, {bool isError = false}) {
    ref
        .read(actionSnackBarProvider)
        .show(SnackMessage(text: message, isError: isError));
  }

  String _basename(String path) {
    final int slash = path.lastIndexOf(RegExp(r'[/\\]'));
    return slash >= 0 && slash + 1 < path.length
        ? path.substring(slash + 1)
        : path;
  }

  Future<void> _runImport(List<String> paths) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final BackgroundJobsController jobs = ref.read(
      backgroundJobsProvider.notifier,
    );
    final bool alreadyRunning = jobs.isActive(BackgroundJobIds.listenImport);
    if (!alreadyRunning) {
      jobs.start(
        id: BackgroundJobIds.listenImport,
        title: l10n.statsImporting(_basename(paths.first)),
      );
    }
    final bool ok = await _controller.importHistory(paths);
    if (!ok) {
      if (!alreadyRunning) {
        jobs.finish(BackgroundJobIds.listenImport);
      }
      if (mounted) {
        _snack(l10n.statsActionFailed, isError: true);
      }
    }
  }

  Future<void> _runExport(String path, {required bool csv}) async {
    final AppLocalizations l10n = AppLocalizations.of(context);
    final BackgroundJobsController jobs = ref.read(
      backgroundJobsProvider.notifier,
    );
    jobs.start(
      id: BackgroundJobIds.listenExport,
      title: l10n.settingsExportHistory,
      detail: _basename(path),
    );
    final bool ok = await _controller.exportHistory(path, csv: csv);
    if (!ok) {
      jobs.finish(BackgroundJobIds.listenExport);
      if (mounted) {
        _snack(l10n.statsActionFailed, isError: true);
      }
    }
  }

  Future<void> _importHistory() async {
    final List<String> paths;
    try {
      paths = await ref.read(statsPickerControllerProvider).pickHistoryFiles();
    } on PickerUnavailable {
      if (!mounted) {
        return;
      }
      final String? path = await showStatsImportDialog(context);
      if (path == null || path.isEmpty || !mounted) {
        return;
      }
      await _runImport(<String>[path]);
      return;
    } on Object catch (error) {
      debugPrint('StatsLayout import picker failed: $error');
      if (mounted) {
        _snack(
          AppLocalizations.of(context).settingsPickerFailed,
          isError: true,
        );
      }
      return;
    }
    if (paths.isEmpty || !mounted) {
      return;
    }
    await _runImport(paths);
  }

  Future<void> _exportHistory() async {
    final bool? csv = await showStatsExportFormatDialog(context);
    if (csv == null || !mounted) {
      return;
    }
    final String? path;
    try {
      path = await ref
          .read(statsPickerControllerProvider)
          .pickExportFile(csv: csv);
    } on PickerUnavailable {
      if (!mounted) {
        return;
      }
      final String? typed = await showStatsExportPathDialog(context, csv: csv);
      if (typed == null || typed.isEmpty || !mounted) {
        return;
      }
      await _runExport(typed, csv: csv);
      return;
    } on Object catch (error) {
      debugPrint('StatsLayout export picker failed: $error');
      if (mounted) {
        _snack(
          AppLocalizations.of(context).settingsPickerFailed,
          isError: true,
        );
      }
      return;
    }
    if (path == null || !mounted) {
      return;
    }
    await _runExport(path, csv: csv);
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
    final String label = statsSourceLabel(l10n, source);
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
    final TabController tabs = _tabs!;
    final AppLocalizations l10n = AppLocalizations.of(context);
    ref.listen<StatsState>(statsControllerProvider, (
      StatsState? previous,
      StatsState next,
    ) {
      if (tabs.index != next.tab.index) {
        tabs.index = next.tab.index;
      }
    });
    final StatsState state = ref.watch(statsControllerProvider);
    final double width = MediaQuery.sizeOf(context).width;
    final bool compact = width < 600;

    final List<UiMenuSection> menuSections = <UiMenuSection>[
      UiMenuSection(
        actions: <UiMenuAction>[
          UiMenuAction(
            id: 'stats.importHistory',
            label: l10n.settingsImportHistory,
            icon: AzuroseIcons.folderOpen,
            onSelected: () => unawaited(_importHistory()),
          ),
          UiMenuAction(
            id: 'stats.exportHistory',
            label: l10n.settingsExportHistory,
            icon: AzuroseIcons.history,
            onSelected: () => unawaited(_exportHistory()),
          ),
        ],
      ),
      UiMenuSection(
        danger: true,
        actions: <UiMenuAction>[
          UiMenuAction(
            id: 'stats.clearHistory',
            label: l10n.settingsClearHistory,
            icon: AzuroseIcons.delete,
            danger: true,
            enabled: (state.totalListens ?? 0) > 0,
            onSelected: () => unawaited(_clearHistory(state.totalListens ?? 0)),
          ),
        ],
      ),
    ];

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        StatsHeaderSection(
          state: state,
          compact: compact,
          menuSections: menuSections,
          onOpenRecap: _openRecap,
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
                      controller: tabs,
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
                    StatsBodySection(
                      state: state,
                      onRetry: () => unawaited(_controller.retry()),
                      onTurnOnHistory: () => unawaited(_turnOnHistory()),
                      onImportHistory: () => unawaited(_importHistory()),
                      onSeeAll: _controller.setTab,
                      onPlayTrack: (String id) =>
                          unawaited(_controller.playTrack(id)),
                      onRemoveSource: (ListenSource source) =>
                          unawaited(_removeSource(source)),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
