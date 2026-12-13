/// Library's play calls (§3.8 Dart rule 2).
///
/// The album grid and the album page ask this controller; they never touch the bridge and never
/// import another feature's `application/` layer (the player bar does not own album playback).
library;

import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Sends library-initiated transport commands.
final class LibraryPlaybackController {
  LibraryPlaybackController(this._ref);

  final Ref _ref;

  /// Plays one album in stored order, optionally starting at [start] (a row index).
  ///
  /// Mirrors `Transport::PlaySource { source: Album }`: the engine resolves the album's tracks,
  /// so only the opaque key crosses the FFI.
  Future<void> playAlbum(String albumKey, {int? start}) async {
    try {
      await _ref.read(bridgeProvider).playAlbum(albumKey, start: start);
    } on Object catch (error) {
      // A failed command must not crash the grid; P5 surfaces it as a notice/toast.
      debugPrint('LibraryPlaybackController.playAlbum failed: $error');
    }
  }
}

/// The library's play controller.
final Provider<LibraryPlaybackController> libraryPlaybackProvider =
    Provider<LibraryPlaybackController>(
      LibraryPlaybackController.new,
      name: 'libraryPlayback',
    );
