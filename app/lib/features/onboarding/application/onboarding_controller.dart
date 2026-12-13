/// First-run detection and the onboarding actions (UX_SPEC §4.10 S16).
///
/// First run is read from the projection store only: the snapshot/meta says
/// no library folder is configured and the library is empty. No marker file
/// is ever written to the user's data directory, so an upgraded 1.0 install
/// (folders configured, whatever its track count) can never be mistaken for
/// a first run. "Skip for now" is remembered in the engine's existing
/// `ui.`-prefixed UI-state store (GAP-U1), not in a new file.
///
/// The folder pick itself goes through the bridge (the Linux portal picker)
/// and the resulting folders are sent as `Library::ScanFolders`; the scan
/// banner and the empty-library states react to the projection from there.
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The persisted "Skip for now" flag, as a JSON text in the `ui.` store.
const String onboardingSkippedUiKey = 'ui.onboarding_skipped';

/// What the onboarding screen and the router gate need to know.
final class OnboardingState {
  const OnboardingState({
    this.skipped,
    this.foldersChosen = false,
    this.picking = false,
    this.pickFailed = false,
    this.pickUnavailable = false,
  });

  /// Null while the persisted skip flag is still loading; then true/false.
  final bool? skipped;

  /// Folders were picked and a scan was sent this session (the projection's
  /// folder count catches up with the next library change, and a cancelled
  /// first scan must not bounce the user back here).
  final bool foldersChosen;

  /// The folder picker is open (or its result is being sent).
  final bool picking;

  /// The picker failed to open; the screen shows its failure sentence and
  /// the same button retries.
  final bool pickFailed;

  /// No system folder picker exists (no FileChooser portal): the screen
  /// says so instead of offering a retry that cannot work, and only Skip
  /// remains (WP5.13 review).
  final bool pickUnavailable;

  OnboardingState copyWith({
    bool? skipped,
    bool? foldersChosen,
    bool? picking,
    bool? pickFailed,
    bool? pickUnavailable,
  }) => OnboardingState(
    skipped: skipped ?? this.skipped,
    foldersChosen: foldersChosen ?? this.foldersChosen,
    picking: picking ?? this.picking,
    pickFailed: pickFailed ?? this.pickFailed,
    pickUnavailable: pickUnavailable ?? this.pickUnavailable,
  );
}

/// Owns the skip flag and the folder-pick flow.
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
    try {
      final Map<String, String> uiState = await _bridge.uiState();
      skipped = uiState[onboardingSkippedUiKey] == 'true';
    } on Object catch (error) {
      // A failed read must not strand a first-run user without onboarding;
      // the projection still gates on folders/track count.
      debugPrint('OnboardingController: ui state read failed: $error');
    }
    if (!_disposed) {
      state = state.copyWith(skipped: skipped);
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
  Future<void> pickFolders() async {
    if (state.picking) {
      return;
    }
    state = state.copyWith(
      picking: true,
      pickFailed: false,
      pickUnavailable: false,
    );
    try {
      final List<String> folders = await _bridge.pickMusicFolders();
      if (folders.isEmpty) {
        state = state.copyWith(picking: false);
        return;
      }
      await _bridge.scanFolders(folders);
      state = state.copyWith(picking: false, foldersChosen: true);
    } on Object catch (error) {
      debugPrint(
        'OnboardingController.pickFolders failed: ${formatBridgeError(error)}',
      );
      state = state.copyWith(
        picking: false,
        pickFailed: true,
        pickUnavailable: isFolderPickerUnavailable(error),
      );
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
/// tracks, no scan running, no folders chosen this session, and no persisted
/// skip. While the skip flag is still loading this stays false, so a skipped
/// user never flashes the welcome screen.
final Provider<bool> onboardingRequiredProvider = Provider<bool>((Ref ref) {
  final ProjectionState projection = ref.watch(projectionProvider);
  final OnboardingState onboarding = ref.watch(onboardingControllerProvider);
  final AppSnapshot? snapshot = projection.snapshot;
  if (projection.status != ProjectionStatus.ready || snapshot == null) {
    return false;
  }
  if (onboarding.skipped != false || onboarding.foldersChosen) {
    return false;
  }
  final LibraryMeta meta = snapshot.libraryMeta;
  return meta.folderCount == 0 &&
      meta.trackCount == 0 &&
      projection.scanProgress == null;
}, name: 'onboardingRequired');
