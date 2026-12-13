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
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The current track's cover path, or null while loading / when it has none.
final class CurrentCoverController extends Notifier<String?> {
  final Map<String, String?> _cache = <String, String?>{};
  String? _requestedKey;
  bool _disposed = false;

  @override
  String? build() {
    ref.onDispose(() => _disposed = true);
    ref.listen<String?>(
      snapshotProvider.select(
        (AppSnapshot? snapshot) => snapshot?.playback.current?.key,
      ),
      _onTrackKey,
    );
    ref.listen<int>(libraryGenerationProvider, (int? previous, int next) {
      if (previous != null && next != previous) {
        // A rescan can replace an album's cover: drop every cached path and
        // look the current track's up again.
        _cache.clear();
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
    String? path;
    var fetched = false;
    try {
      path = await ref.read(bridgeProvider).trackCoverPath(key);
      fetched = true;
    } on Object catch (error) {
      debugPrint('CurrentCoverController: cover lookup failed: $error');
    }
    if (_disposed) {
      return;
    }
    if (_requestedKey == key) {
      _requestedKey = null;
    }
    if (!fetched) {
      return;
    }
    _cache[key] = path;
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
