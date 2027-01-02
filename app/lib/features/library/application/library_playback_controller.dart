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
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_documents.dart';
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
  /// (WP6.4); iOS makes sure the app's Documents folder is a library folder;
  /// desktop keeps the bridge command unchanged.
  Future<void> rescanLibrary() async {
    if (_ref.read(capabilitiesProvider).isAndroid) {
      final bool? refreshed = await AndroidPlatform.refreshLibraryFeed();
      if (refreshed != null) {
        return;
      }
    }
    await _guard(
      () => _ref.read(capabilitiesProvider).isIos
          ? rescanIosLibrary(_bridge)
          : _bridge.rescanLibrary(),
      'rescanLibrary',
    );
  }

  /// Cancels the running scan (the scan banner's action, UX_SPEC §8.4).
  Future<void> cancelScan() => _guard(() => _bridge.cancelScan(), 'cancelScan');

  /// Cancels the running ReplayGain scan from the shared floating progress card.
  Future<void> cancelReplayGain() =>
      _guard(() => _bridge.cancelReplayGain(), 'cancelReplayGain');

  bool _pickingMusic = false;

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
  }) => _pickAndScan(
    pick: () => _ref.read(capabilitiesProvider).isIos
        ? IosPlatform.pickIosMusicFolders()
        : _bridge.pickMusicFolders(),
    scan: _bridge.scanFolders,
    failureText: failureText,
    unavailableText: unavailableText,
  );

  /// Opens the audio-file picker and sends chosen tracks as `Library::ScanFiles`.
  Future<AddMusicOutcome> pickAndScanMusicFiles({
    required String failureText,
    required String unavailableText,
  }) => _pickAndScan(
    pick: _bridge.pickMusicFiles,
    scan: _bridge.scanFiles,
    failureText: failureText,
    unavailableText: unavailableText,
  );

  /// Android "Add music": requests media permissions and refreshes the MediaStore/SAF
  /// library feed so empty-library recovery scans the device's music.
  Future<void> requestAndroidMusicAccess({
    required String deniedText,
    required String refreshFailedText,
  }) async {
    final AndroidPermissions? permissions =
        await AndroidPlatform.requestPermissions();
    if (permissions == null || !permissions.audio) {
      _showError(deniedText);
      return;
    }
    final bool refreshed = await AndroidPlatform.refreshLibraryFeed() ?? false;
    if (!refreshed) {
      _showError(refreshFailedText);
    }
  }

  /// iOS "Add files": the picked files are copied into the app's Documents
  /// folder, which is then scanned as a library folder.
  Future<AddMusicOutcome> pickAndImportIosFiles({
    required String failureText,
    required String unavailableText,
  }) => _pickAndScan(
    pick: IosPlatform.pickIosMusicFiles,
    scan: (List<String> files) => scanIosDocuments(_bridge),
    failureText: failureText,
    unavailableText: unavailableText,
  );

  /// The shared pick flow. [pick] returns null when no picker exists and an
  /// empty list when the user cancelled.
  Future<AddMusicOutcome> _pickAndScan({
    required Future<List<String>?> Function() pick,
    required Future<void> Function(List<String> paths) scan,
    required String failureText,
    required String unavailableText,
  }) async {
    // The iOS plugin refuses a second picker itself and knows whether the first one is still on
    // screen, so an answer iOS never sent cannot block the button here.
    if (_pickingMusic && !_ref.read(capabilitiesProvider).isIos) {
      return AddMusicOutcome.busy;
    }
    _pickingMusic = true;
    try {
      final List<String>? paths = await pick();
      if (paths == null) {
        _showError(unavailableText);
        return AddMusicOutcome.unavailable;
      }
      if (paths.isEmpty) {
        return AddMusicOutcome.cancelled;
      }
      await scan(paths);
      return AddMusicOutcome.started;
    } on Object catch (error) {
      if (IosPlatform.isPickerBusy(error)) {
        return AddMusicOutcome.busy;
      }
      debugPrint(
        'LibraryPlaybackController add music failed: '
        '${formatBridgeError(error)}',
      );
      final bool unavailable = isFolderPickerUnavailable(error);
      final String? code = IosPlatform.pickerErrorCode(error);
      final String message = unavailable
          ? unavailableText
          : code == null
          ? failureText
          : '$failureText ($code)';
      _showError(message);
      return unavailable ? AddMusicOutcome.unavailable : AddMusicOutcome.failed;
    } finally {
      _pickingMusic = false;
    }
  }

  void _showError(String text) => _ref
      .read(actionSnackBarProvider)
      .show(SnackMessage(text: text, isError: true));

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
