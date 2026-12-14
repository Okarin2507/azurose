/// The Stats page's immutable state (WP5.7 review r1 split, D-28): tabs, period
/// summary, due offer, import banner and the all-time source counts.
library;

import 'package:azurose/core/bridge/bridge.dart';

/// The Stats page's tabs (UX_SPEC §4.9).
enum StatsTab { overview, tracks, artists, albums, history }

/// Immutable page state.
final class StatsState {
  const StatsState({
    required this.period,
    required this.tab,
    this.summary,
    this.pending = false,
    this.showProgress = false,
    this.failed = false,
    this.listeningStatsOn,
    this.totalListens,
    this.recapDue,
    this.dueSummary,
    this.importingFile,
    this.lastImport,
    this.coverByTrackId = const <String, String?>{},
    this.lifetimeSources,
  });

  /// The selected period (rolling range or the picked month/year chip).
  final RecapPeriod period;
  final StatsTab tab;

  /// The selected period's summary; null until the first compute lands.
  final RecapSummary? summary;

  /// A compute for [period] is in flight.
  final bool pending;

  /// The pending compute has run long enough for the thin progress line (§8.1).
  final bool showProgress;

  /// The last compute (or settings/total read) failed.
  final bool failed;

  /// Whether listening history is on; null while the settings read is in flight.
  final bool? listeningStatsOn;

  /// How many listens the whole history holds; null while unread.
  final int? totalListens;

  /// The recap period the engine offered and the user has not dismissed/completed.
  final RecapPeriod? recapDue;

  /// The due card's own summary, once its compute lands.
  final RecapSummary? dueSummary;

  /// Basename of the file an import is currently merging, or null when idle.
  final String? importingFile;

  /// The latest import report, shown on the History tab.
  final ListenImportDone? lastImport;

  /// Album-cover paths by ranked track id, resolved in the application layer.
  final Map<String, String?> coverByTrackId;

  /// All-time per-source listen counts (the Lifetime summary's sources), once
  /// computed for the History tab's per-source removal; null while unknown.
  final List<RecapSourceCount>? lifetimeSources;

  bool get hasNoHistory => totalListens == 0;

  StatsState copyWith({
    RecapPeriod? period,
    StatsTab? tab,
    RecapSummary? summary,
    bool clearSummary = false,
    bool? pending,
    bool? showProgress,
    bool? failed,
    bool? listeningStatsOn,
    int? totalListens,
    RecapPeriod? recapDue,
    bool clearRecapDue = false,
    RecapSummary? dueSummary,
    bool clearDueSummary = false,
    String? importingFile,
    bool clearImporting = false,
    ListenImportDone? lastImport,
    Map<String, String?>? coverByTrackId,
    List<RecapSourceCount>? lifetimeSources,
    bool clearLifetimeSources = false,
  }) => StatsState(
    period: period ?? this.period,
    tab: tab ?? this.tab,
    summary: clearSummary ? null : (summary ?? this.summary),
    pending: pending ?? this.pending,
    showProgress: showProgress ?? this.showProgress,
    failed: failed ?? this.failed,
    listeningStatsOn: listeningStatsOn ?? this.listeningStatsOn,
    totalListens: totalListens ?? this.totalListens,
    recapDue: clearRecapDue ? null : (recapDue ?? this.recapDue),
    dueSummary: clearDueSummary ? null : (dueSummary ?? this.dueSummary),
    importingFile: clearImporting
        ? null
        : (importingFile ?? this.importingFile),
    lastImport: lastImport ?? this.lastImport,
    coverByTrackId: coverByTrackId ?? this.coverByTrackId,
    lifetimeSources: clearLifetimeSources
        ? null
        : (lifetimeSources ?? this.lifetimeSources),
  );
}
