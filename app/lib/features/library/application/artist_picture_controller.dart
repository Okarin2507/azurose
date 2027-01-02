/// Artist pictures (GAP-B3, WP5.16c): the query the artist header shows and
/// the change / reset / refresh hooks behind its menu.
///
/// The picture itself arrives live: `ArtistPictureChanged` events fold into
/// the projection store, and the header prefers that latest event over this
/// query's answer for its artist key. The Change hook takes an image path;
/// the picker UI that produces one belongs to the overlays (WP5.6).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The picture currently resolved for one artist, keyed by its folded key.
final artistPictureProvider =
    FutureProvider.autoDispose.family<ArtistPicture?, String>(
      (Ref ref, String artistKey) =>
          ref.read(bridgeProvider).artistPicture(artistKey),
      retry: (int retryCount, Object error) => null,
      name: 'artistPicture',
    );

/// Sends the artist-picture commands (GAP-B3).
final class ArtistPictureCommands {
  ArtistPictureCommands(this._ref);

  final Ref _ref;

  /// Opens the portal image picker; null when cancelled, [PickerUnavailable] without a portal.
  Future<String?> pickPictureFile() async {
    try {
      return await _ref.read(bridgeProvider).pickCoverImage();
    } on Object catch (error) {
      if (isFolderPickerUnavailable(error)) {
        throw const PickerUnavailable();
      }
      debugPrint('ArtistPictureCommands.pickPictureFile failed: $error');
      return null;
    }
  }

  /// Sets the user-customized picture from a local image file.
  Future<void> changePicture({
    required String artistKey,
    required String imagePath,
  }) => _guard(
    () => _ref
        .read(bridgeProvider)
        .changeArtistPicture(artistKey: artistKey, imagePath: imagePath),
    'changeArtistPicture',
  );

  /// Removes the customized picture; the auto-fetched one takes over.
  Future<void> resetPicture(String artistKey) => _guard(
    () => _ref.read(bridgeProvider).resetArtistPicture(artistKey),
    'resetArtistPicture',
  );

  /// Re-fetches one artist's picture online.
  Future<void> refreshPicture({
    required String artistKey,
    String artistName = '',
  }) => _guard(
    () => _ref
        .read(bridgeProvider)
        .refreshArtistPicture(artistKey: artistKey, artistName: artistName),
    'refreshArtistPicture',
  );

  Future<void> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
    } on Object catch (error) {
      debugPrint('ArtistPictureCommands.$name failed: $error');
    }
  }
}

/// The library's artist-picture commands.
final Provider<ArtistPictureCommands> artistPictureCommandsProvider =
    Provider<ArtistPictureCommands>(
      ArtistPictureCommands.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'artistPictureCommands',
    );
