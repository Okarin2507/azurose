/// The Stats page state (UX_SPEC §4.9 S14, §8.1): the period's summary, the history-off
/// and empty flags, the pending recap-due card and the history tools.
///
/// Aggregation belongs to Rust (§7.3 rule 6): the controller sends `ComputeRecap` for the
/// selected period and folds the summary in when `History::RecapReady` arrives for its
/// request id. A `ListensChanged` (or an import finishing) reloads the current period.
/// The page is dumb (§3.8 rule 2): it reads this state and calls these methods; the
/// dialogs the ⋮ menu opens live in presentation and hand their answers back here.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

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
  );
}

/// Owns the Stats page: period computes, due-recap offers, history tools.
final class StatsController extends Notifier<StatsState> {
  Bridge get _bridge => ref.read(bridgeProvider);

  int _nextRequest = 0;
  int _periodGeneration = 0;
  int? _pendingPeriodRequest;
  int? _pendingDueRequest;
  Timer? _progressTimer;
  bool _disposed = false;

  /// How long a compute may pend before the progress line shows (§8.1: 300 ms).
  static const Duration progressAfter = Duration(milliseconds: 300);

  @override
  StatsState build() {
    ref.onDispose(() {
      _disposed = true;
      _progressTimer?.cancel();
    });
    // A new listen or import changes every period's numbers: recompute the open one.
    ref.listen<int>(
      projectionProvider.select((ProjectionState s) => s.listensVersion),
      (int? previous, int next) {
        if (previous != null && next != previous) {
          unawaited(_reloadTotalsAndSummary());
        }
      },
    );
    ref.listen<RecapReady?>(
      projectionProvider.select((ProjectionState s) => s.recapReady),
      (RecapReady? previous, RecapReady? next) {
        if (next == null || identical(previous, next)) {
          return;
        }
        unawaited(_onRecapReady(next));
      },
    );
    ref.listen<RecapPeriod?>(
      projectionProvider.select((ProjectionState s) => s.recapDue),
      (RecapPeriod? previous, RecapPeriod? next) {
        if (next == null || next == previous) {
          return;
        }
        _offerDue(next);
      },
    );
    ref.listen<ListenImportDone?>(
      projectionProvider.select((ProjectionState s) => s.listenImportDone),
      (ListenImportDone? previous, ListenImportDone? next) {
        if (next == null || identical(previous, next)) {
          return;
        }
        if (!_disposed) {
          state = state.copyWith(clearImporting: true, lastImport: next);
        }
      },
    );
    ref.listen<int>(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.settingsGeneration ?? 0,
      ),
      (int? previous, int next) {
        if (previous != null && next != previous) {
          unawaited(_loadSettingsFlag());
        }
      },
    );
    unawaited(_loadSettingsFlag());
    unawaited(_reloadTotalsAndSummary());
    // A due recap announced before this page mounted (engine start-up check) is already
    // in the projection state; offer it without waiting for the next event.
    final RecapPeriod? due = ref.read(
      projectionProvider.select((ProjectionState s) => s.recapDue),
    );
    if (due != null) {
      _offerDue(due);
    }
    return const StatsState(
      period: RecapPeriod.last4Weeks(),
      tab: StatsTab.overview,
    );
  }

  /// Selects a rolling range or a picked month/year (the one time control, UX-D25).
  void setPeriod(RecapPeriod period) {
    if (period == state.period) {
      return;
    }
    state = state.copyWith(period: period, failed: false);
    unawaited(_compute(period));
  }

  /// Selects a tab (UI state only).
  void setTab(StatsTab tab) {
    if (tab != state.tab) {
      state = state.copyWith(tab: tab);
    }
  }

  /// Re-runs the current period's compute (the error state's "Try again").
  Future<void> retry() => _compute(state.period);

  /// Turns listening history on (the history-off state's action, §8.1): reads the live
  /// settings, flips `ListeningStats`, saves the whole struct. False when the save fails.
  Future<bool> turnOnHistory() async {
    try {
      final AppSettings settings = await _bridge.settings();
      await _bridge.saveSettings(settings.copyWith(listeningStats: true));
      if (!_disposed) {
        state = state.copyWith(listeningStatsOn: true);
      }
      return true;
    } on Object catch (error) {
      debugPrint('StatsController.turnOnHistory failed: $error');
      return false;
    }
  }

  /// Starts a history import; the banner clears when `ListenImportDone` arrives.
  Future<bool> importHistory(List<String> paths) async {
    state = state.copyWith(
      importingFile: paths.isEmpty ? '' : _basename(paths.first),
    );
    try {
      await _bridge.importListens(paths);
      return true;
    } on Object catch (error) {
      debugPrint('StatsController.importHistory failed: $error');
      if (!_disposed) {
        state = state.copyWith(clearImporting: true);
      }
      return false;
    }
  }

  /// Writes the whole history to [dest] (JSON Lines or CSV).
  Future<bool> exportHistory(String dest, {required bool csv}) async {
    try {
      await _bridge.exportListens(dest, csv: csv);
      return true;
    } on Object catch (error) {
      debugPrint('StatsController.exportHistory failed: $error');
      return false;
    }
  }

  /// Deletes the whole history; the surface confirmed with the listen count first (§8.3).
  Future<bool> clearHistory() async {
    try {
      await _bridge.clearListens();
      await _reloadTotalsAndSummary();
      return true;
    } on Object catch (error) {
      debugPrint('StatsController.clearHistory failed: $error');
      return false;
    }
  }

  /// Deletes one source's imported listens; the surface confirmed first.
  Future<bool> clearSource(ListenSource source) async {
    try {
      await _bridge.clearListensSource(source);
      await _reloadTotalsAndSummary();
      return true;
    } on Object catch (error) {
      debugPrint('StatsController.clearSource failed: $error');
      return false;
    }
  }

  /// Plays one ranked track by its library id (legacy Stats row behaviour).
  Future<void> playTrack(String trackId) async {
    try {
      await _bridge.playTracks(trackKeys: <String>[trackId]);
    } on Object catch (error) {
      debugPrint('StatsController.playTrack failed: $error');
    }
  }

  /// Dismisses the due card: marks the recap seen so it is not offered again (§4.9).
  Future<void> dismissDue() async {
    final RecapPeriod? due = state.recapDue;
    if (due == null) {
      return;
    }
    state = state.copyWith(clearRecapDue: true, clearDueSummary: true);
    _pendingDueRequest = null;
    try {
      await _bridge.markRecapSeen(due);
    } on Object catch (error) {
      debugPrint('StatsController.dismissDue failed: $error');
    }
  }

  /// The recap story finished the due period (its last slide was left): the due card has
  /// done its job, so clear it locally. The seen marker itself is the story's to send.
  void completeDue(RecapPeriod period) {
    if (state.recapDue == period) {
      state = state.copyWith(clearRecapDue: true, clearDueSummary: true);
      _pendingDueRequest = null;
    }
  }

  void _offerDue(RecapPeriod period) {
    if (_disposed || state.recapDue == period) {
      return;
    }
    state = state.copyWith(recapDue: period, clearDueSummary: true);
    // Even ids; the recap story controller uses odd ones (shared engine cache).
    final int request = (++_nextRequest) * 2;
    _pendingDueRequest = request;
    unawaited(_runCompute(request, period, isDue: true));
  }

  Future<void> _reloadTotalsAndSummary() async {
    try {
      final int total = await _bridge.listensTotal();
      if (!_disposed) {
        state = state.copyWith(totalListens: total);
      }
    } on Object catch (error) {
      debugPrint('StatsController.listensTotal failed: $error');
    }
    await _compute(state.period);
  }

  Future<void> _loadSettingsFlag() async {
    try {
      final AppSettings settings = await _bridge.settings();
      if (!_disposed) {
        state = state.copyWith(listeningStatsOn: settings.listeningStats);
      }
    } on Object catch (error) {
      debugPrint('StatsController.settings failed: $error');
    }
  }

  Future<void> _compute(RecapPeriod period) async {
    final int generation = ++_periodGeneration;
    final int request = (++_nextRequest) * 2;
    _pendingPeriodRequest = request;
    _progressTimer?.cancel();
    if (!_disposed) {
      state = state.copyWith(pending: true, showProgress: false, failed: false);
    }
    _progressTimer = Timer(progressAfter, () {
      if (!_disposed && generation == _periodGeneration && state.pending) {
        state = state.copyWith(showProgress: true);
      }
    });
    try {
      await _bridge.computeRecap(request: request, period: period);
    } on Object catch (error) {
      debugPrint('StatsController.computeRecap failed: $error');
      // The ready event may still arrive for the due request; a failed send for the
      // page period settles as the error state when nothing is on screen yet.
      if (!_disposed && generation == _periodGeneration) {
        _progressTimer?.cancel();
        state = state.copyWith(
          pending: false,
          showProgress: false,
          failed: true,
        );
      }
    }
  }

  Future<void> _runCompute(
    int request,
    RecapPeriod period, {
    required bool isDue,
  }) async {
    try {
      await _bridge.computeRecap(request: request, period: period);
    } on Object catch (error) {
      debugPrint('StatsController.computeRecap(due) failed: $error');
      if (!_disposed && _pendingDueRequest == request) {
        _pendingDueRequest = null;
      }
    }
  }

  Future<void> _onRecapReady(RecapReady ready) async {
    if (_disposed) {
      return;
    }
    final bool isDue = ready.request == _pendingDueRequest;
    final bool isPeriod = ready.request == _pendingPeriodRequest;
    if (!isDue && !isPeriod) {
      return;
    }
    try {
      final RecapSummary? summary = await _bridge.recapSummary(ready.request);
      if (_disposed || summary == null) {
        return;
      }
      if (isDue && _pendingDueRequest == ready.request) {
        _pendingDueRequest = null;
        state = state.copyWith(dueSummary: summary);
      }
      if (isPeriod && _pendingPeriodRequest == ready.request) {
        _pendingPeriodRequest = null;
        _progressTimer?.cancel();
        state = state.copyWith(
          summary: summary,
          pending: false,
          showProgress: false,
          failed: false,
        );
        unawaited(_resolveCovers(summary));
      }
    } on Object catch (error) {
      debugPrint('StatsController.recapSummary failed: $error');
      if (!_disposed && isPeriod && state.summary == null) {
        _progressTimer?.cancel();
        state = state.copyWith(
          pending: false,
          showProgress: false,
          failed: true,
        );
      }
    }
  }

  /// Resolves album covers for the summary's ranked ids (bounded: this period's lists).
  Future<void> _resolveCovers(RecapSummary summary) async {
    final Set<String> ids = <String>{
      for (final RankedTrack track in summary.topTracks)
        if (track.id != null) track.id!,
      for (final RankedArtist artist in summary.topArtists)
        if (artist.sampleId != null) artist.sampleId!,
      for (final RankedAlbum album in summary.topAlbums)
        if (album.id != null) album.id!,
    };
    final Map<String, String?> resolved = <String, String?>{
      ...state.coverByTrackId,
    };
    bool changed = false;
    for (final String id in ids) {
      if (resolved.containsKey(id)) {
        continue;
      }
      String? path;
      try {
        path = await _bridge.trackCoverPath(id);
      } on Object catch (error) {
        debugPrint('StatsController.trackCoverPath failed: $error');
      }
      if (_disposed) {
        return;
      }
      resolved[id] = path;
      changed = true;
    }
    if (changed && !_disposed) {
      state = state.copyWith(coverByTrackId: resolved);
    }
  }

  static String _basename(String path) {
    final int slash = path.lastIndexOf('/');
    return slash < 0 ? path : path.substring(slash + 1);
  }
}

/// The Stats page's controller.
final NotifierProvider<StatsController, StatsState> statsControllerProvider =
    NotifierProvider<StatsController, StatsState>(
      StatsController.new,
      // Engine commands are not idempotent: never retry them behind the user's back.
      retry: (int retryCount, Object error) => null,
      name: 'stats',
    );
