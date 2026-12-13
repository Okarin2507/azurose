/// Library's play calls (§3.8 Dart rule 2).
///
/// The album grid, the library tabs and the detail pages ask this controller;
/// they never touch the bridge and never import another feature's
/// `application/` layer (the player bar does not own library playback).
/// Key-based scopes (GAP-B1) are sent as-is: Rust builds the track list, so
/// no whole-library key list ever crosses the FFI from Dart.
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// How a "Add music" folder pick ended (WP5.13 review).
enum AddMusicOutcome {
  /// Folders were chosen and the scan was sent.
  started,

  /// The user cancelled the picker; nothing changed.
  cancelled,

  /// A pick is already in flight (the guard refused a second one).
  busy,

  /// The picker failed to open; a snackbar says so.
  failed,

  /// No system folder picker exists; a snackbar says so (no useless retry).
  unavailable,
}

/// Sends library-initiated transport and scan commands.
final class LibraryPlaybackController {
  LibraryPlaybackController(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Plays one album in stored order, optionally starting at [start] (a row index).
  ///
  /// Mirrors `Transport::PlaySource { source: Album }`: the engine resolves the album's tracks,
  /// so only the opaque key crosses the FFI.
  Future<void> playAlbum(String albumKey, {int? start, bool? shuffle}) =>
      _guard(
        () => _bridge.playAlbum(albumKey, start: start, shuffle: shuffle),
        'playAlbum',
      );

  /// Plays a key-based [scope] (artist, the filtered album grid, an album
  /// selection, the whole filtered track list). A null [sort] keeps the
  /// scope's natural order; [start] indexes into the scoped, sorted list.
  Future<void> playScope(
    TrackScope scope, {
    LibrarySort? sort,
    TrackFilter filter = const TrackFilter(),
    int? start,
    bool? shuffle,
  }) => _guard(
    () => _bridge.playScope(
      scope,
      sort: sort,
      filter: filter,
      start: start,
      shuffle: shuffle,
    ),
    'playScope',
  );

  /// Scans one album for ReplayGain and writes its tags (GAP-E7).
  Future<void> scanReplayGainAlbum(String albumKey) => _guard(
    () => _bridge.scanReplayGainAlbum(albumKey),
    'scanReplayGainAlbum',
  );

  /// Starts a library rescan (the empty states' secondary action).
  Future<void> rescanLibrary() =>
      _guard(() => _bridge.rescanLibrary(), 'rescanLibrary');

  /// Cancels the running scan (the scan banner's action, UX_SPEC §8.4).
  Future<void> cancelScan() => _guard(() => _bridge.cancelScan(), 'cancelScan');

  bool _pickingMusicFolders = false;

  /// "Add music": opens the folder picker and, when folders were chosen,
  /// sends them as `Library::ScanFolders` (WP5.13; onboarding does the same
  /// through its own controller so Library never imports onboarding).
  ///
  /// Re-entry is guarded, so two quick clicks never open two pickers. A
  /// failure is surfaced as an error snackbar ([failureText], or
  /// [unavailableText] when no system picker exists) rather than logged and
  /// swallowed; cancelling the picker changes nothing. Both texts are
  /// required so no call site can silently swallow a failure (WP5.13
  /// re-review).
  Future<AddMusicOutcome> pickAndScanMusicFolders({
    required String failureText,
    required String unavailableText,
  }) async {
    if (_pickingMusicFolders) {
      return AddMusicOutcome.busy;
    }
    _pickingMusicFolders = true;
    try {
      final List<String> folders = await _bridge.pickMusicFolders();
      if (folders.isEmpty) {
        return AddMusicOutcome.cancelled;
      }
      await _bridge.scanFolders(folders);
      return AddMusicOutcome.started;
    } on Object catch (error) {
      debugPrint(
        'LibraryPlaybackController.pickAndScanMusicFolders failed: '
        '${formatBridgeError(error)}',
      );
      final bool unavailable = isFolderPickerUnavailable(error);
      _ref
          .read(actionSnackBarProvider)
          .show(
            SnackMessage(
              text: unavailable ? unavailableText : failureText,
              isError: true,
            ),
          );
      return unavailable ? AddMusicOutcome.unavailable : AddMusicOutcome.failed;
    } finally {
      _pickingMusicFolders = false;
    }
  }

  Future<void> _guard(Future<void> Function() action, String name) async {
    try {
      await action();
    } on Object catch (error) {
      // A failed command must not crash the grid; the engine notice surfaces it.
      debugPrint('LibraryPlaybackController.$name failed: $error');
    }
  }
}

/// The folded artist key for one artist [name], or null when the name is a
/// collaboration the engine splits into several artists (`A & B`, `A, B`,
/// `(feat. B)`): those have no single key, and the bridge offers no
/// name-to-key query, so Go-to-artist stays hidden for them.
///
/// Mirrors the engine's 1.0 identity (`trim` + Unicode lowercase,
/// `crates/azurose-core/src/library_view/search.rs` `artist_key`) and its
/// `split_artists` separator set, ASCII and fullwidth alike
/// (`& ＆ + , ， ; ； / ／ 、 ×` plus a `feat.`/`ft.` word); the artist page
/// it opens tolerates a stale key with its not-found state.
String? libraryArtistKey(String name) {
  final String trimmed = name.trim();
  if (trimmed.isEmpty) {
    return 'unknown artist';
  }
  if (RegExp(
    r'[&＆+,，;；/／、×]|\b(?:feat|ft)\.',
    caseSensitive: false,
  ).hasMatch(trimmed)) {
    return null;
  }
  return trimmed.toLowerCase();
}

/// The library's play controller.
final Provider<LibraryPlaybackController> libraryPlaybackProvider =
    Provider<LibraryPlaybackController>(
      LibraryPlaybackController.new,
      retry: (int retryCount, Object error) => null,
      name: 'libraryPlayback',
    );
