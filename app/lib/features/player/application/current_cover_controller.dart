/// The current track's cover path (WP5.1).
///
/// The playback `TrackRef` carries no cover path, so the bridge looks the
/// cover up from the track's album (`Bridge.trackCoverPath`). This controller
/// owns that lookup: it watches the current track key, serves repeats from a
/// per-key cache (a track change is the only fetch, never a position tick),
/// drops stale results when the track moved on, and clears the cache on a
/// library generation change (a rescan can replace an album's cover). On
/// failure the path stays null and the surfaces show the letter tile.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The current track's cover path, or null while loading / when it has none.
final class CurrentCoverController extends Notifier<String?> {
  final Map<String, String?> _cache = <String, String?>{};
  String? _requestedKey;
  bool _disposed = false;

  /// Monotonic lookup generation (review WP5.1 Nit 3): bumped on every
  /// cache clear, so a fetch started before a rescan cannot overwrite the
  /// post-rescan result when it lands late.
  int _lookupGeneration = 0;

  @override
  String? build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<String?>(
      snapshotProvider.select(
        (AppSnapshot? snapshot) => snapshot?.playback.current?.key,
      ),
      _onTrackKey,
    );
    ref.listen<String?>(
      projectionProvider.select(
        (ProjectionState s) => s.snapshot?.platform.accent?.trackId,
      ),
      (String? previous, String? next) {
        if (next == null || !next.startsWith('ytm:')) {
          return;
        }
        final String? currentKey = ref
            .read(snapshotProvider)
            ?.playback
            .current
            ?.key;
        if (currentKey == next && state == null && _requestedKey != next) {
          _cache.remove(next);
          _onTrackKey(null, next);
        }
      },
    );
    ref.listen<int>(libraryGenerationProvider, (int? previous, int next) {
      if (previous != null && next != previous) {
        // A rescan can replace an album's cover: drop every cached path and
        // look the current track's up again. The generation bump invalidates
        // any fetch still in flight from before the rescan.
        _cache.clear();
        _lookupGeneration++;
        _requestedKey = null;
        final String? key = ref.read(snapshotProvider)?.playback.current?.key;
        if (key != null) {
          _onTrackKey(null, key);
        }
      }
    });
    // A track may already be current when this provider is first read; sync
    // after the build returns (state does not exist yet inside build, so a
    // fireImmediately listener would throw).
    final String? currentKey = ref
        .read(snapshotProvider)
        ?.playback
        .current
        ?.key;
    if (currentKey != null) {
      scheduleMicrotask(() {
        if (!_disposed) {
          _onTrackKey(null, currentKey);
        }
      });
    }
    return null;
  }

  void _onTrackKey(String? previous, String? key) {
    if (key == null) {
      _requestedKey = null;
      if (state != null) {
        state = null;
      }
      return;
    }
    if (_cache.containsKey(key)) {
      final String? cached = _cache[key];
      if (state != cached) {
        state = cached;
      }
      return;
    }
    if (_requestedKey == key) {
      return;
    }
    // No stale cover from the previous track while the lookup runs.
    if (state != null) {
      state = null;
    }
    _requestedKey = key;
    unawaited(_fetch(key));
  }

  Future<void> _fetch(String key) async {
    final int generation = _lookupGeneration;
    String? path;
    var fetched = false;
    try {
      path = await ref.read(bridgeProvider).trackCoverPath(key);
      fetched = true;
    } on Object catch (error) {
      debugPrint('CurrentCoverController: cover lookup failed: $error');
    }
    if (_disposed || generation != _lookupGeneration) {
      // A rescan superseded this lookup while it ran: drop the result (and
      // leave _requestedKey alone — the post-rescan fetch owns it now).
      return;
    }
    if (_requestedKey == key) {
      _requestedKey = null;
    }
    if (!fetched) {
      return;
    }
    if (path != null || !key.startsWith('ytm:')) {
      _cache[key] = path;
    }
    // Publish only when this track is still current (a fast skip must not
    // flash the previous track's cover).
    if (ref.read(snapshotProvider)?.playback.current?.key == key &&
        state != path) {
      state = path;
    }
  }
}

/// The current track's cover path for the player surfaces.
final NotifierProvider<CurrentCoverController, String?> currentCoverProvider =
    NotifierProvider<CurrentCoverController, String?>(
      CurrentCoverController.new,
      name: 'currentCover',
    );
