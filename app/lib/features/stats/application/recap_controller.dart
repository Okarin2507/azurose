/// The recap story's state (UX_SPEC §4.9 S15, §8.1): one period's summary, computed
/// off-thread like the Stats page's, plus the seen-marker rule for how the story ends.
///
/// The story is a fullscreen dialog route; this controller is keyed by period so the
/// page builds from the route parameter alone. Slide position is presentation state.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The story's load phase.
enum RecapPhase { loading, ready, failed }

/// Immutable story state.
final class RecapState {
  const RecapState({
    required this.period,
    required this.phase,
    this.summary,
    this.fromDue = false,
    this.coverByTrackId = const <String, String?>{},
  });

  final RecapPeriod period;
  final RecapPhase phase;
  final RecapSummary? summary;

  /// Album-cover paths by slide track id, resolved after the summary lands.
  final Map<String, String?> coverByTrackId;

  /// Opened from the due card (the engine offered this period), which changes the
  /// seen-marker rule on close.
  final bool fromDue;

  /// The empty state (§8.1): a ready summary with nothing in it.
  bool get isEmpty => phase == RecapPhase.ready && (summary?.listens ?? 0) == 0;

  RecapState copyWith({
    RecapPhase? phase,
    RecapSummary? summary,
    bool? fromDue,
    Map<String, String?>? coverByTrackId,
  }) => RecapState(
    period: period,
    phase: phase ?? this.phase,
    summary: summary ?? this.summary,
    fromDue: fromDue ?? this.fromDue,
    coverByTrackId: coverByTrackId ?? this.coverByTrackId,
  );
}

/// The feature-wide recap request-id allocator (review r1 blocker 2): every
/// compute — Stats page periods, due cards, lifetime sources, story recaps —
/// takes the next id from this one counter, so no two controllers can ever
/// claim the same engine cache slot.
int _nextRecapRequestId = 0;

/// The next recap compute request id.
int nextRecapRequestId() => ++_nextRecapRequestId;

/// Computes and holds one period's recap summary.
final class RecapController extends Notifier<RecapState> {
  RecapController(this.period);

  final RecapPeriod period;

  Bridge get _bridge => ref.read(bridgeProvider);

  int _request = 0;
  int? _engineRequest;
  bool _disposed = false;

  /// The story was opened from the due card rather than by picking a period by hand.
  ///
  /// Set by the page right after opening; the seen rule reads it on close.
  void markFromDue() {
    if (!state.fromDue && !_disposed) {
      state = state.copyWith(fromDue: true);
    }
  }

  @override
  RecapState build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<RecapReady?>(
      projectionProvider.select((ProjectionState s) => s.recapReady),
      (RecapReady? previous, RecapReady? next) {
        if (next == null || identical(previous, next)) {
          return;
        }
        if (next.request == _engineRequest && next.period == period) {
          unawaited(_load(next.request));
        }
      },
    );
    unawaited(_start());
    return RecapState(period: period, phase: RecapPhase.loading);
  }

  /// Recomputes (the error state's "Try again").
  Future<void> retry() async {
    state = state.copyWith(phase: RecapPhase.loading);
    await _start();
  }

  /// Closes the story with the seen rule of §4.9: `MarkRecapSeen` when the user leaves
  /// the last slide ([completed] — Done / Open stats / advancing past the end), but
  /// only for a recap the engine offered or a period that has ended: marking a running
  /// hand-opened month seen would suppress its real due later. Esc / X mid-story
  /// ([completed] false) never marks, so the due card stays.
  Future<void> close({required bool completed}) async {
    if (!completed) {
      return;
    }
    final bool periodEnded = period.hasEnded(DateTime.now());
    if (!state.fromDue && !periodEnded) {
      return;
    }
    try {
      await _bridge.markRecapSeen(period);
    } on Object catch (error) {
      debugPrint('RecapController.close failed: $error');
    }
  }

  Future<void> _start() async {
    _request++;
    final int local = _request;
    final int engineRequest = nextRecapRequestId();
    _engineRequest = engineRequest;
    // No state write here: build() calls _start before the initial loading state
    // exists, and retry() sets loading itself.
    try {
      await _bridge.computeRecap(request: engineRequest, period: period);
    } on Object catch (error) {
      debugPrint('RecapController.computeRecap failed: $error');
      if (!_disposed && local == _request) {
        state = state.copyWith(phase: RecapPhase.failed);
      }
    }
  }

  Future<void> _load(int engineRequest) async {
    try {
      final RecapSummary? summary = await _bridge.recapSummary(engineRequest);
      if (_disposed ||
          summary == null ||
          engineRequest != _engineRequest ||
          (summary.period != null && summary.period != period)) {
        return;
      }
      state = state.copyWith(phase: RecapPhase.ready, summary: summary);
      unawaited(_resolveCovers(summary));
    } on Object catch (error) {
      debugPrint('RecapController.recapSummary failed: $error');
      if (!_disposed) {
        state = state.copyWith(phase: RecapPhase.failed);
      }
    }
  }

  /// Resolves the few covers the slides show (top artist/track/albums).
  ///
  /// Fresh entries merge into the current map at write time (review r1 nit).
  Future<void> _resolveCovers(RecapSummary summary) async {
    final Set<String> ids = <String>{
      if (summary.topArtists.isNotEmpty &&
          summary.topArtists.first.sampleId != null)
        summary.topArtists.first.sampleId!,
      for (final RankedTrack track in summary.topTracks.take(3))
        if (track.id != null) track.id!,
      for (final RankedAlbum album in summary.topAlbums.take(3))
        if (album.id != null) album.id!,
      if (summary.firstListen?.id != null) summary.firstListen!.id!,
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
        debugPrint('RecapController.trackCoverPath failed: $error');
      }
      if (_disposed) {
        return;
      }
      fresh[id] = path;
    }
    if (fresh.isNotEmpty && !_disposed) {
      state = state.copyWith(
        coverByTrackId: <String, String?>{...state.coverByTrackId, ...fresh},
      );
    }
  }
}

/// One period's recap story state.
final recapControllerProvider = NotifierProvider.autoDispose
    .family<RecapController, RecapState, RecapPeriod>(
      RecapController.new,
      retry: (int retryCount, Object error) => null,
      name: 'recap',
    );
