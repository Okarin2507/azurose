/// The O6 lyrics batch's engine calls (WP5.6).
///
/// The batch runs in the engine over the folders the dialog queues; progress and the summary
/// arrive as `Lyrics::BatchProgress` / `BatchFinished` and are folded into the projection store.
/// Providers come from the live settings, so a provider switched off is never queried.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The lyrics batch operations.
final class LyricsBatchActions {
  LyricsBatchActions(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// The configured library folders, the dialog's starting targets.
  Future<List<String>> libraryFolders() async {
    try {
      final AppSettings settings = await _bridge.settings();
      return settings.libraryFolders;
    } on Object catch (error) {
      debugPrint('LyricsBatchActions.libraryFolders failed: $error');
      return const <String>[];
    }
  }

  /// Opens the native folder picker; empty means cancelled. No portal throws
  /// [PickerUnavailable] so the dialog can offer a typed path.
  Future<List<String>> pickFolders() async {
    try {
      return await _bridge.pickMusicFolders();
    } on Object catch (error) {
      if (isFolderPickerUnavailable(error)) {
        throw const PickerUnavailable();
      }
      debugPrint('LyricsBatchActions.pickFolders failed: $error');
      return const <String>[];
    }
  }

  /// Starts the batch and returns its job id, or null when the command was refused.
  Future<int?> start({
    required List<String> targets,
    required LyricsSaveMode saveMode,
    required bool skipExisting,
  }) async {
    try {
      return await _bridge.startLyricsBatch(
        targets: targets,
        saveMode: saveMode,
        skipExisting: skipExisting,
      );
    } on Object catch (error) {
      debugPrint('LyricsBatchActions.start failed: $error');
      return null;
    }
  }

  /// Stops the running batch.
  Future<void> cancel() async {
    try {
      await _bridge.cancelLyricsBatch();
    } on Object catch (error) {
      debugPrint('LyricsBatchActions.cancel failed: $error');
    }
  }
}

/// The live settings the batch dialog validates its provider switches against.
final FutureProvider<AppSettings> settingsForLyricsBatchProvider =
    FutureProvider<AppSettings>(
      (Ref ref) {
        ref.watch(
          projectionProvider.select(
            (ProjectionState state) => state.snapshot?.settingsGeneration ?? 0,
          ),
        );
        return ref.read(bridgeProvider).settings();
      },
      retry: (int retryCount, Object error) => null,
      name: 'settingsForLyricsBatch',
    );

/// The lyrics batch actions.
final Provider<LyricsBatchActions> lyricsBatchActionsProvider =
    Provider<LyricsBatchActions>(
      LyricsBatchActions.new,
      // Engine commands are not idempotent: never retry them.
      retry: (int retryCount, Object error) => null,
      name: 'lyricsBatchActions',
    );
