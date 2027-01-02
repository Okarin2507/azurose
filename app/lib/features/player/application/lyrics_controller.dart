/// The Lyrics tab's commands (WP5.4): reload-on-attach and Search online.
///
/// §3.8 Dart rule 2: the tab reads the projection store's lyrics and calls
/// this controller; it never touches the bridge. The snapshot carries no
/// lyrics, so a pane that opens after the engine loaded the current track
/// asks for one reload per track (the result arrives as `Lyrics::Updated`).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// What a Search online attempt ended with.
enum LyricsSearchOutcome {
  /// A candidate was applied; its lyrics arrive as `Lyrics::Updated`.
  applied,

  /// Every provider answered and none had lyrics to save.
  noneFound,

  /// The search failed (providers unreachable, engine closed, …).
  unreachable,

  /// The current track changed while searching; nothing was applied and
  /// the caller must not surface the outcome on the new track.
  staleTrack,
}

/// Reload and online-search commands for the current track's lyrics.
final class LyricsController {
  LyricsController(this._ref);

  final Ref _ref;
  String? _requestedKey;

  /// Asks the engine to (re)load the current track's lyrics when the store
  /// holds none for [currentKey] yet. Called by the Lyrics tab when it shows
  /// and when the track changes under it; deduped per key.
  ///
  /// Returns false only when the reload command itself failed, so the tab
  /// can leave its loading state instead of spinning forever (WP5.4 review).
  Future<bool> ensureLyrics(String? currentKey) async {
    if (currentKey == null || _requestedKey == currentKey) {
      return true;
    }
    final LyricsUpdated? lyrics = _ref.read(lyricsProvider);
    if (lyrics?.trackId == currentKey && lyrics?.doc != null) {
      _requestedKey = currentKey;
      return true;
    }
    _requestedKey = currentKey;
    try {
      await _ref.read(bridgeProvider).reloadLyrics();
      return true;
    } on Object catch (error) {
      debugPrint('LyricsController.ensureLyrics failed: $error');
      _requestedKey = null;
      return false;
    }
  }

  /// Drops the per-key reload dedupe (the tab's Reload button).
  void forgetRequested() => _requestedKey = null;

  /// Searches the providers for the current track and applies the best
  /// candidate (save sidecar `.lrc` beside the file — the desktop pane; the
  /// lyric picker dialog is WP5.6's). The applied doc arrives as
  /// `Lyrics::Updated`, so the pane does not patch its own state.
  ///
  /// The track key is captured before the search: if playback moved to
  /// another track while the providers answered, the attempt aborts as
  /// [LyricsSearchOutcome.staleTrack] without applying (WP5.4 review).
  Future<LyricsSearchOutcome> searchOnlineAndApplyBest() async {
    final Track? current = _ref.read(snapshotProvider)?.playback.current;
    if (current == null) {
      return LyricsSearchOutcome.noneFound;
    }
    final String targetKey = current.key;
    final List<OnlineLyricCandidate> candidates;
    try {
      candidates = await _ref
          .read(bridgeProvider)
          .searchOnlineLyrics(
            title: current.title,
            artist: current.artist,
            album: current.album,
            durationS: current.durationS > 0 ? current.durationS : null,
          );
    } on Object catch (error) {
      debugPrint('LyricsController.searchOnlineLyrics failed: $error');
      return LyricsSearchOutcome.unreachable;
    }
    if (_ref.read(snapshotProvider)?.playback.current?.key != targetKey) {
      return LyricsSearchOutcome.staleTrack;
    }
    OnlineLyricCandidate? best;
    for (final OnlineLyricCandidate candidate in candidates) {
      if (!candidate.canApply) {
        continue;
      }
      if (candidate.best || best == null) {
        best = candidate;
        if (candidate.best) {
          break;
        }
      }
    }
    if (best == null) {
      return LyricsSearchOutcome.noneFound;
    }
    try {
      await _ref
          .read(bridgeProvider)
          .applyLyrics(
            trackId: current.key,
            text: best.text!,
            target: LyricsSaveTarget.sidecar,
          );
    } on Object catch (error) {
      debugPrint('LyricsController.applyLyrics failed: $error');
      return LyricsSearchOutcome.unreachable;
    }
    // The applied doc arrives by event; allow the next track to reload.
    _requestedKey = current.key;
    return LyricsSearchOutcome.applied;
  }
}

/// The lyrics controller.
final Provider<LyricsController> lyricsControllerProvider =
    Provider<LyricsController>(
      LyricsController.new,
      retry: (int retryCount, Object error) => null,
      name: 'lyricsController',
    );
