/// Per-track cover path cache for the Up next queue rows.
///
/// The playback `TrackRef` carries no cover path, so queue rows look up local
/// album thumbnails and cached YouTube Music artwork through
/// `Bridge.trackCoverPath`. Fetches run with bounded concurrency so scrolling
/// or opening a long YouTube Music mix never floods the network or blocking
/// pool, and per-key `select` ensures each row rebuilds only when its own
/// cover resolves (§7.3).
library;

import 'dart:async';
import 'dart:collection';

import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Bounded in-memory cache of `trackKey -> coverPath?` for Up next rows.
final class QueueCoverCacheNotifier extends Notifier<Map<String, String?>> {
  /// Caps concurrent bridge lookups (local disk + YTM artwork downloads).
  static const int maxConcurrentFetches = 4;

  /// Bounds retained entries so very large queues keep memory flat.
  static const int maxCachedEntries = 500;

  final ListQueue<String> _pending = ListQueue<String>();
  final Set<String> _queued = <String>{};
  final Set<String> _inFlight = <String>{};
  final ListQueue<String> _order = ListQueue<String>();
  final Map<String, String?> _pendingUpdates = <String, String?>{};
  bool _flushScheduled = false;
  int _generation = 0;
  bool _disposed = false;

  @override
  Map<String, String?> build() {
    ref.onDispose(() {
      _disposed = true;
      _flushScheduled = false;
      _pending.clear();
      _queued.clear();
      _inFlight.clear();
      _order.clear();
      _pendingUpdates.clear();
    });
    ref.listen<int>(libraryGenerationProvider, (int? previous, int next) {
      if (previous != null && next != previous) {
        _generation++;
        _flushScheduled = false;
        _pending.clear();
        _queued.clear();
        _order.clear();
        _pendingUpdates.clear();
        if (state.isNotEmpty) {
          state = const <String, String?>{};
        }
      }
    });
    return const <String, String?>{};
  }

  /// Ensures [trackKey]'s cover path is queued for lookup if not yet cached.
  void request(String trackKey) {
    if (_disposed ||
        trackKey.isEmpty ||
        state.containsKey(trackKey) ||
        _queued.contains(trackKey) ||
        _inFlight.contains(trackKey)) {
      return;
    }
    _queued.add(trackKey);
    _pending.addLast(trackKey);
    _pump();
  }

  void _pump() {
    while (!_disposed &&
        _inFlight.length < maxConcurrentFetches &&
        _pending.isNotEmpty) {
      final String key = _pending.removeFirst();
      _queued.remove(key);
      if (state.containsKey(key) || _inFlight.contains(key)) {
        continue;
      }
      _inFlight.add(key);
      unawaited(_fetch(key, _generation));
    }
  }

  Future<void> _fetch(String key, int generation) async {
    String? path;
    try {
      final String? raw = await ref.read(bridgeProvider).trackCoverPath(key);
      path = (raw != null && raw.isNotEmpty) ? raw : null;
    } on Object {
      path = null;
    } finally {
      _inFlight.remove(key);
      if (!_disposed) {
        _pump();
      }
    }
    if (_disposed || generation != _generation) {
      return;
    }
    _pendingUpdates[key] = path;
    if (!_flushScheduled) {
      _flushScheduled = true;
      scheduleMicrotask(() => _flushUpdates(generation));
    }
  }

  void _flushUpdates(int generation) {
    if (_disposed || generation != _generation) {
      return;
    }
    _flushScheduled = false;
    if (_pendingUpdates.isEmpty) {
      return;
    }
    final Map<String, String?> next = Map<String, String?>.of(state);
    _pendingUpdates.forEach((String key, String? path) {
      if (!next.containsKey(key)) {
        _order.addLast(key);
        while (_order.length > maxCachedEntries) {
          final String evicted = _order.removeFirst();
          next.remove(evicted);
        }
      }
      next[key] = path;
    });
    _pendingUpdates.clear();
    state = Map<String, String?>.unmodifiable(next);
  }
}

/// Cached cover paths for upcoming queue rows, keyed by track runtime key.
final NotifierProvider<QueueCoverCacheNotifier, Map<String, String?>>
queueCoverCacheProvider =
    NotifierProvider<QueueCoverCacheNotifier, Map<String, String?>>(
      QueueCoverCacheNotifier.new,
    );
