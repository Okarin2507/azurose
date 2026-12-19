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
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_platform.dart';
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

  /// Starts a library rescan (the empty states' secondary action). Android
  /// re-gathers the MediaStore/SAF feed through the platform plugin first
  /// (WP6.4); desktop keeps the bridge command unchanged.
  Future<void> rescanLibrary() async {
    if (_ref.read(capabilitiesProvider).isAndroid) {
      final bool? refreshed = await AndroidPlatform.refreshLibraryFeed();
      if (refreshed != null) {
        return;
      }
    }
    await _guard(() => _bridge.rescanLibrary(), 'rescanLibrary');
  }

  /// Cancels the running scan (the scan banner's action, UX_SPEC §8.4).
  Future<void> cancelScan() => _guard(() => _bridge.cancelScan(), 'cancelScan');

  bool _pickingMusicFolders = false;

  /// "Add music": opens the folder picker and, when folders were chosen,
  /// sends them as `Library::ScanFolders` (WP5.13; onboarding does the same
  /// through its own controller so Library never imports onboarding).
  ///
  /// On iOS the picker is the Swift document picker (`IosPlatform`) instead
  /// of the bridge's Linux portal picker. Re-entry is guarded, so two quick
  /// clicks never open two pickers. A failure is surfaced as an error
  /// snackbar ([failureText], or [unavailableText] when no system picker
  /// exists) rather than logged and swallowed; cancelling the picker changes
  /// nothing. Both texts are required so no call site can silently swallow a
  /// failure (WP5.13 re-review).
  Future<AddMusicOutcome> pickAndScanMusicFolders({
    required String failureText,
    required String unavailableText,
  }) async {
    if (_pickingMusicFolders) {
      return AddMusicOutcome.busy;
    }
    _pickingMusicFolders = true;
    try {
      final List<String> folders;
      if (_ref.read(capabilitiesProvider).isIos) {
        final List<String>? roots = await IosPlatform.pickIosMusicFolders();
        if (roots == null) {
          _ref
              .read(actionSnackBarProvider)
              .show(SnackMessage(text: unavailableText, isError: true));
          return AddMusicOutcome.unavailable;
        }
        folders = roots;
      } else {
        folders = await _bridge.pickMusicFolders();
      }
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

/// The library's play controller.
final Provider<LibraryPlaybackController> libraryPlaybackProvider =
    Provider<LibraryPlaybackController>(
      LibraryPlaybackController.new,
      retry: (int retryCount, Object error) => null,
      name: 'libraryPlayback',
    );
