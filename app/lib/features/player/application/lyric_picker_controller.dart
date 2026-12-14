/// The O5 lyric picker's engine calls (WP5.6, GAP-B2).
///
/// Search is an async engine query; applying one candidate is a command whose outcome arrives as
/// `Lyrics::Updated` plus a notice. The desktop target is a `.lrc` sidecar beside the file; the
/// mobile build passes the cache target instead.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The lyric picker operations.
final class LyricPickerActions {
  LyricPickerActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Searches the enabled lyrics providers for one track's metadata.
  Future<List<OnlineLyricCandidate>> search({
    required String title,
    required String artist,
    required String album,
    double? durationS,
  }) async {
    try {
      return await _bridge.searchOnlineLyrics(
        title: title,
        artist: artist,
        album: album,
        durationS: durationS,
      );
    } on Object catch (error) {
      debugPrint('LyricPickerActions.search failed: $error');
      return const <OnlineLyricCandidate>[];
    }
  }

  /// Saves the chosen candidate's text for [trackId].
  Future<bool> apply({
    required String trackId,
    required String text,
    LyricsSaveTarget target = LyricsSaveTarget.sidecar,
  }) async {
    try {
      await _bridge.applyLyrics(trackId: trackId, text: text, target: target);
      return true;
    } on Object catch (error) {
      debugPrint('LyricPickerActions.apply failed: $error');
      return false;
    }
  }
}

/// The lyric picker actions.
final Provider<LyricPickerActions> lyricPickerActionsProvider =
    Provider<LyricPickerActions>(
      LyricPickerActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'lyricPickerActions',
    );
