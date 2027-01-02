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
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'package:azurose/features/stats/application/recap_controller.dart'
    show nextRecapRequestId;
import 'package:azurose/features/stats/application/stats_state.dart';

export 'package:azurose/features/stats/application/stats_state.dart';

/// Owns the Stats page: period computes, due-recap offers, history tools.
final class StatsController extends Notifier<StatsState> {
  Bridge get _bridge => ref.read(bridgeProvider);

  int _periodGeneration = 0;
  int? _pendingPeriodRequest;
  int? _pendingDueRequest;
  int? _pendingLifetimeRequest;
  Timer? _progressTimer;
  bool _disposed = false;
  bool _hasListeners = true;
  bool _dirtyOnResume = false;

  /// How long a compute may pend before the progress line shows (§8.1: 300 ms).
  static const Duration progressAfter = Duration(milliseconds: 300);

  @override
  StatsState build() {
    ref.onCancel(() {
      _hasListeners = false;
    });
    ref.onResume(() {
      _hasListeners = true;
      if (_dirtyOnResume && !_disposed) {
        _dirtyOnResume = false;
        unawaited(_reloadTotalsAndSummary());
        if (state.tab == StatsTab.history) {
          _ensureLifetimeSources();
        }
      }
    });
    ref.onDispose(() {
      _disposed = true;
      _progressTimer?.cancel();
    });
    // A new listen or import changes every period's numbers: recompute the open one
    // immediately when Stats is watched, or defer until the user returns to Stats.
    ref.listen<int>(
      projectionProvider.select((ProjectionState s) => s.listensVersion),
      (int? previous, int next) {
        if (previous != null && next != previous) {
          if (!_disposed) {
            state = state.copyWith(clearLifetimeSources: true);
          }
          _pendingLifetimeRequest = null;
          if (!_hasListeners) {
            _dirtyOnResume = true;
            return;
          }
          unawaited(_reloadTotalsAndSummary());
          if (!_disposed && state.tab == StatsTab.history) {
            _ensureLifetimeSources();
          }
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
    // in the projection state; offer it without waiting for the next event. The due
    // field rides the returned initial state and its compute starts on a microtask,
    // after build() has installed that state (review r1 blocker 1).
    final RecapPeriod? due = ref.read(
      projectionProvider.select((ProjectionState s) => s.recapDue),
    );
    if (due != null) {
      scheduleMicrotask(() {
        if (!_disposed) {
          _startDueCompute(due);
        }
      });
    }
    return StatsState(
      period: const RecapPeriod.last4Weeks(),
      tab: StatsTab.overview,
      recapDue: due,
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

  /// Selects a tab. Opening History also (re)computes the all-time per-source
  /// counts its removal rows and confirmation name (review r1 blocker 3).
  void setTab(StatsTab tab) {
    if (tab != state.tab) {
      state = state.copyWith(tab: tab);
      if (tab == StatsTab.history) {
        _ensureLifetimeSources();
      }
    }
  }

  /// Computes the Lifetime summary once for its all-time source counts.
  void _ensureLifetimeSources() {
    if (_disposed || _pendingLifetimeRequest != null) {
      return;
    }
    final int request = nextRecapRequestId();
    _pendingLifetimeRequest = request;
    unawaited(_runCompute(request, const RecapPeriod.lifetime()));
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
    if (paths.isEmpty) {
      return false;
    }
    state = state.copyWith(importingFile: _basename(paths.first));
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
    _startDueCompute(period);
  }

  /// Sends the due card's compute; the pending id routes its answer back.
  void _startDueCompute(RecapPeriod period) {
    if (_disposed || state.recapDue != period) {
      return;
    }
    final int request = nextRecapRequestId();
    _pendingDueRequest = request;
    unawaited(_runCompute(request, period));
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
    final int request = nextRecapRequestId();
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
        if (_pendingPeriodRequest == request) {
          _pendingPeriodRequest = null;
        }
        _progressTimer?.cancel();
        state = state.copyWith(
          pending: false,
          showProgress: false,
          failed: true,
        );
      }
    }
  }

  Future<void> _runCompute(int request, RecapPeriod period) async {
    try {
      await _bridge.computeRecap(request: request, period: period);
    } on Object catch (error) {
      debugPrint('StatsController.computeRecap($period) failed: $error');
      if (!_disposed && _pendingDueRequest == request) {
        _pendingDueRequest = null;
      }
      if (!_disposed && _pendingLifetimeRequest == request) {
        _pendingLifetimeRequest = null;
      }
    }
  }

  Future<void> _onRecapReady(RecapReady ready) async {
    if (_disposed) {
      return;
    }
    final bool isDue = ready.request == _pendingDueRequest;
    final bool isPeriod = ready.request == _pendingPeriodRequest;
    final bool isLifetime = ready.request == _pendingLifetimeRequest;
    if (!isDue && !isPeriod && !isLifetime) {
      return;
    }
    try {
      final RecapSummary? summary = await _bridge.recapSummary(ready.request);
      if (_disposed) {
        return;
      }
      if (summary == null) {
        if (isDue && _pendingDueRequest == ready.request) {
          _pendingDueRequest = null;
        }
        if (isLifetime && _pendingLifetimeRequest == ready.request) {
          _pendingLifetimeRequest = null;
        }
        if (isPeriod && _pendingPeriodRequest == ready.request) {
          _pendingPeriodRequest = null;
          _progressTimer?.cancel();
          state = state.copyWith(
            pending: false,
            showProgress: false,
            failed: true,
          );
        }
        return;
      }
      if (isDue && _pendingDueRequest == ready.request) {
        _pendingDueRequest = null;
        state = state.copyWith(dueSummary: summary);
      }
      if (isLifetime && _pendingLifetimeRequest == ready.request) {
        _pendingLifetimeRequest = null;
        state = state.copyWith(lifetimeSources: summary.sources);
      }
      if (isPeriod && _pendingPeriodRequest == ready.request) {
        _pendingPeriodRequest = null;
        _progressTimer?.cancel();
        state = state.copyWith(
          summary: summary,
          lifetimeSources: summary.period == const RecapPeriod.lifetime()
              ? summary.sources
              : null,
          pending: false,
          showProgress: false,
          failed: false,
        );
        unawaited(_resolveCovers(summary));
      }
    } on Object catch (error) {
      debugPrint('StatsController.recapSummary failed: $error');
      if (_disposed) {
        return;
      }
      if (isDue && _pendingDueRequest == ready.request) {
        _pendingDueRequest = null;
      }
      if (isLifetime && _pendingLifetimeRequest == ready.request) {
        _pendingLifetimeRequest = null;
      }
      if (isPeriod && _pendingPeriodRequest == ready.request) {
        _pendingPeriodRequest = null;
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
  ///
  /// Fresh entries merge into whatever the map holds when the loop finishes, so two
  /// overlapping resolutions never overwrite each other's entries (review r1 nit).
  Future<void> _resolveCovers(RecapSummary summary) async {
    final Set<String> ids = <String>{
      for (final RankedTrack track in summary.topTracks)
        if (track.id != null) track.id!,
      for (final RankedArtist artist in summary.topArtists)
        if (artist.sampleId != null) artist.sampleId!,
      for (final RankedAlbum album in summary.topAlbums)
        if (album.id != null) album.id!,
    };
    final Map<String, String?> fresh = <String, String?>{};
    for (final String id in ids) {
      if (state.coverByTrackId.containsKey(id) || fresh.containsKey(id)) {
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
      fresh[id] = path;
    }
    if (!_disposed && identical(state.summary, summary)) {
      final Map<String, String?> pruned = <String, String?>{
        for (final String id in ids)
          if (fresh.containsKey(id))
            id: fresh[id]
          else if (state.coverByTrackId.containsKey(id))
            id: state.coverByTrackId[id],
      };
      state = state.copyWith(coverByTrackId: pruned);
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
