/// First-run detection and the onboarding actions (UX_SPEC §4.10 S16).
///
/// First run is read from the projection store only: the snapshot/meta says
/// no library folder is configured and the library is empty. No marker file
/// is ever written to the user's data directory, so an upgraded 1.0 install
/// (folders configured, whatever its track count) can never be mistaken for
/// a first run. "Skip for now" is remembered in the engine's existing
/// `ui.`-prefixed UI-state store (GAP-U1), not in a new file.
///
/// Desktop: the folder pick goes through the bridge (the Linux portal picker)
/// and the resulting folders are sent as `Library::ScanFolders`; the scan
/// banner and the empty-library states react to the projection from there.
/// iOS (WP9.7): folders and single files both come from the Swift document
/// picker; picked files are copied into the app's Documents folder.
/// Android (WP6.5): the primary action requests the media/notification runtime
/// permissions through the platform channel, then asks the plugin to refresh
/// the MediaStore/SAF feed and rescan; completion is remembered in the same
/// `ui.` store so an empty library does not re-show the welcome screen.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_documents.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The persisted "Skip for now" flag, as a JSON text in the `ui.` store.
const String onboardingSkippedUiKey = 'ui.onboarding_skipped';

/// Android permission onboarding completed (persisted UI state; WP6.5).
const String onboardingAndroidCompletedUiKey = 'ui.android_onboarded';

/// What the onboarding screen and the router gate need to know.
final class OnboardingState {
  const OnboardingState({
    this.skipped,
    this.foldersChosen = false,
    this.completed = false,
    this.picking = false,
    this.pickFailed = false,
    this.filesFailed = false,
    this.pickErrorCode,
    this.pickUnavailable = false,
    this.androidDenied = false,
    this.androidRefreshFailed = false,
  });

  /// Null while the persisted skip / completion flags are still loading; then true/false.
  final bool? skipped;

  /// Folders were picked and a scan was sent this session (the projection's
  /// folder count catches up with the next library change, and a cancelled
  /// first scan must not bounce the user back here).
  final bool foldersChosen;

  /// Android: permission was granted and the feed refresh started (persisted).
  final bool completed;

  /// The picker / permission prompt is open (or its result is being sent).
  final bool picking;

  /// The folder picker failed to open; the screen shows its failure sentence and
  /// the same button retries.
  final bool pickFailed;

  /// iOS: the picked files could not be added; the same button retries.
  final bool filesFailed;

  /// Native picker error code when [pickFailed] or [filesFailed] is true.
  final String? pickErrorCode;

  /// No system folder picker exists (no FileChooser portal): the screen
  /// says so instead of offering a retry that cannot work, and only Skip
  /// remains (WP5.13 review).
  final bool pickUnavailable;

  /// Android: the media permission was refused; show the recovery sentence.
  final bool androidDenied;

  /// Android: the permission was granted but the library feed refresh failed;
  /// the same button retries instead of leaving onboarding.
  final bool androidRefreshFailed;

  OnboardingState copyWith({
    bool? skipped,
    bool? foldersChosen,
    bool? completed,
    bool? picking,
    bool? pickFailed,
    bool? filesFailed,
    String? pickErrorCode,
    bool clearPickErrorCode = false,
    bool? pickUnavailable,
    bool? androidDenied,
    bool? androidRefreshFailed,
  }) => OnboardingState(
    skipped: skipped ?? this.skipped,
    foldersChosen: foldersChosen ?? this.foldersChosen,
    completed: completed ?? this.completed,
    picking: picking ?? this.picking,
    pickFailed: pickFailed ?? this.pickFailed,
    filesFailed: filesFailed ?? this.filesFailed,
    pickErrorCode: clearPickErrorCode
        ? null
        : (pickErrorCode ?? this.pickErrorCode),
    pickUnavailable: pickUnavailable ?? this.pickUnavailable,
    androidDenied: androidDenied ?? this.androidDenied,
    androidRefreshFailed: androidRefreshFailed ?? this.androidRefreshFailed,
  );
}

/// Owns the skip/completion flags and the pick / permission flows.
final class OnboardingController extends Notifier<OnboardingState> {
  bool _disposed = false;

  @override
  OnboardingState build() {
    ref.onDispose(() => _disposed = true);
    unawaited(_loadSkipped());
    return const OnboardingState();
  }

  Bridge get _bridge => ref.read(bridgeProvider);

  Future<void> _loadSkipped() async {
    bool skipped = false;
    bool completed = false;
    try {
      final Map<String, String> uiState = await _bridge.uiState();
      skipped = uiState[onboardingSkippedUiKey] == 'true';
      completed = uiState[onboardingAndroidCompletedUiKey] == 'true';
    } on Object catch (error) {
      // A failed read must not strand a first-run user without onboarding;
      // the projection still gates on folders/track count.
      debugPrint('OnboardingController: ui state read failed: $error');
    }
    if (!_disposed) {
      state = state.copyWith(skipped: skipped, completed: completed);
    }
  }

  /// "Skip for now": leave onboarding for good (persisted), landing in
  /// Library's empty state; it is not repeated on the next launch (§4.10).
  void skip() {
    state = state.copyWith(skipped: true);
    unawaited(_persistSkipped());
  }

  Future<void> _persistSkipped() async {
    try {
      await _bridge.setUiState(<String, String?>{
        onboardingSkippedUiKey: 'true',
      });
    } on Object catch (error) {
      debugPrint('OnboardingController: skip persist failed: $error');
    }
  }

  /// "Choose folders": open the picker, then send `Library::ScanFolders`.
  ///
  /// Cancelling the picker leaves everything unchanged; a picker failure
  /// raises [OnboardingState.pickFailed] so the screen can say so inline,
  /// and a missing system picker raises [OnboardingState.pickUnavailable].
  Future<void> pickFolders() => _pickAndScan(
    // WP9.6/WP9.7: the iOS document picker lives in the Swift plugin and
    // returns security-scoped folder roots; the bridge picker is Linux-only.
    pick: () =>
        _isIos ? IosPlatform.pickIosMusicFolders() : _bridge.pickMusicFolders(),
    scan: _bridge.scanFolders,
    files: false,
  );

  /// iOS "Add files": the plugin copies the picked files into the app's
  /// Documents folder, which is then scanned as a library folder. A failure
  /// raises [OnboardingState.filesFailed].
  Future<void> pickIosFiles() => _pickAndScan(
    pick: IosPlatform.pickIosMusicFiles,
    scan: (List<String> paths) => scanIosDocuments(_bridge),
    files: true,
  );

  bool get _isIos => ref.read(capabilitiesProvider).isIos;

  /// Picks that have not answered yet; only iOS can have more than one.
  int _openPicks = 0;

  /// The shared pick flow. [pick] returns null when no picker exists and an
  /// empty list when the user cancelled.
  Future<void> _pickAndScan({
    required Future<List<String>?> Function() pick,
    required Future<void> Function(List<String> paths) scan,
    required bool files,
  }) async {
    // The iOS plugin refuses a second picker itself and knows whether the
    // first one is still on screen, so an answer iOS never sent cannot block
    // the buttons here.
    if (_openPicks > 0 && !_isIos) {
      return;
    }
    _openPicks++;
    state = state.copyWith(
      picking: true,
      pickFailed: false,
      filesFailed: false,
      clearPickErrorCode: true,
      pickUnavailable: false,
    );
    bool scanned = false;
    bool failed = false;
    String? errorCode;
    bool unavailable = false;
    try {
      final List<String>? paths = await pick();
      unavailable = paths == null;
      if (paths != null && paths.isNotEmpty) {
        await scan(paths);
        scanned = true;
      }
    } on Object catch (error) {
      if (!IosPlatform.isPickerBusy(error)) {
        debugPrint(
          'OnboardingController pick failed: ${formatBridgeError(error)}',
        );
        failed = true;
        errorCode = IosPlatform.pickerErrorCode(error);
        unavailable = isFolderPickerUnavailable(error);
      }
    }
    _openPicks--;
    if (!_disposed) {
      state = state.copyWith(
        picking: _openPicks > 0,
        foldersChosen: scanned ? true : null,
        pickFailed: failed && !files ? true : null,
        filesFailed: failed && files ? true : null,
        pickErrorCode: failed ? errorCode : null,
        pickUnavailable: unavailable ? true : null,
      );
    }
  }

  /// Android: request media/notification permissions, then refresh the feed.
  ///
  /// The plugin's `refreshLibraryFeed` re-gathers MediaStore/SAF, pushes it to
  /// the engine and sends the rescan; completion is persisted so an empty
  /// library lands on the normal empty state instead of looping back here.
  Future<void> requestAndroidAccess() async {
    if (state.picking) {
      return;
    }
    state = state.copyWith(
      picking: true,
      androidDenied: false,
      androidRefreshFailed: false,
      pickFailed: false,
    );
    final AndroidPermissions? permissions =
        await AndroidPlatform.requestPermissions();
    if (_disposed) {
      return;
    }
    if (permissions == null || !permissions.audio) {
      state = state.copyWith(picking: false, androidDenied: true);
      return;
    }
    final bool refreshed = await AndroidPlatform.refreshLibraryFeed() ?? false;
    if (_disposed) {
      return;
    }
    if (!refreshed) {
      state = state.copyWith(picking: false, androidRefreshFailed: true);
      return;
    }
    try {
      await _bridge.setUiState(<String, String?>{
        onboardingAndroidCompletedUiKey: 'true',
      });
    } on Object catch (error) {
      debugPrint(
        'OnboardingController: Android completion persist failed: $error',
      );
    }
    if (!_disposed) {
      state = state.copyWith(picking: false, completed: true);
    }
  }
}

/// The onboarding controller.
final NotifierProvider<OnboardingController, OnboardingState>
onboardingControllerProvider =
    NotifierProvider<OnboardingController, OnboardingState>(
      OnboardingController.new,
      retry: (int retryCount, Object error) => null,
      name: 'onboarding',
    );

/// Whether the first-run screen must show now (the router's gate, §4.10).
///
/// True only on a ready projection with no configured library folder, no
/// tracks, no scan running, no folders chosen this session, no Android
/// completion, and no persisted skip. While the skip flag is still loading
/// this stays false, so a skipped user never flashes the welcome screen.
final Provider<bool> onboardingRequiredProvider = Provider<bool>((Ref ref) {
  final ({
    ProjectionStatus status,
    int? folderCount,
    int? trackCount,
    bool scanning,
  })
  gate = ref.watch(
    projectionProvider.select(
      (ProjectionState s) => (
        status: s.status,
        folderCount: s.snapshot?.libraryMeta.folderCount,
        trackCount: s.snapshot?.libraryMeta.trackCount,
        scanning: s.scanProgress != null,
      ),
    ),
  );
  if (gate.status != ProjectionStatus.ready ||
      gate.folderCount == null ||
      gate.trackCount == null) {
    return false;
  }
  final OnboardingState onboarding = ref.watch(onboardingControllerProvider);
  if (onboarding.skipped != false ||
      onboarding.foldersChosen ||
      onboarding.completed) {
    return false;
  }
  return gate.folderCount == 0 && gate.trackCount == 0 && !gate.scanning;
}, name: 'onboardingRequired');
