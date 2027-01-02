/// The O5 album cover picker's engine calls (WP5.6).
///
/// Search and apply are separate: the dialog lists candidates while the engine downloads only the
/// chosen one, so a picker never writes anything the user did not choose. Local images go through
/// the same core sanity limits as downloaded covers; Reset clears the cached cover.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// One cover search: the candidates plus whether any provider failed, so the picker can say
/// "Could not search" instead of "No covers found".
final class CoverSearchResult {
  const CoverSearchResult({required this.candidates, required this.failed});

  final List<OnlineCoverCandidate> candidates;
  final bool failed;
}

/// The cover picker operations.
final class CoverPickerActions {
  CoverPickerActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Searches the enabled artwork providers for [artist] / [album].
  Future<CoverSearchResult> search({
    required String artist,
    required String album,
  }) async {
    try {
      return CoverSearchResult(
        candidates: await _bridge.searchOnlineAlbumCovers(
          artist: artist,
          album: album,
        ),
        failed: false,
      );
    } on Object catch (error) {
      debugPrint('CoverPickerActions.search failed: $error');
      return const CoverSearchResult(
        candidates: <OnlineCoverCandidate>[],
        failed: true,
      );
    }
  }

  /// Opens the image picker; null when cancelled. A platform without a portal throws
  /// [PickerUnavailable], which the dialog turns into the typed-path fallback.
  Future<String?> pickImage() async {
    try {
      return await _bridge.pickCoverImage();
    } on Object catch (error) {
      if (isFolderPickerUnavailable(error)) {
        throw const PickerUnavailable();
      }
      debugPrint('CoverPickerActions.pickImage failed: $error');
      return null;
    }
  }

  /// Stores [urls] (a candidate's full-size urls) on [albumKey].
  Future<bool> applyUrls(String albumKey, List<String> urls) => _guard(
    () => _bridge.setAlbumCoverFromUrls(albumKey: albumKey, urls: urls),
  );

  /// Stores a local image file on [albumKey].
  Future<bool> applyFile(String albumKey, String path) => _guard(
    () => _bridge.setAlbumCoverFromFile(albumKey: albumKey, imagePath: path),
  );

  /// Removes the cached cover on [albumKey].
  Future<bool> reset(String albumKey) =>
      _guard(() => _bridge.resetAlbumCover(albumKey));

  Future<bool> _guard(Future<void> Function() action) async {
    try {
      await action();
      return true;
    } on Object catch (error) {
      debugPrint('CoverPickerActions command failed: $error');
      return false;
    }
  }
}

/// The cover picker actions.
final Provider<CoverPickerActions> coverPickerActionsProvider =
    Provider<CoverPickerActions>(
      CoverPickerActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'coverPickerActions',
    );
