/// Native file pickers for the Stats page's history import/export actions.
///
/// Kept out of `stats_controller.dart` so each file stays inside §3.8 size limits.
/// Cancelling returns an empty list / null; a missing platform picker throws
/// [PickerUnavailable] so the layout can fall back to the typed-path dialogs.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// File-picker helpers for Stats history import and export.
final class StatsPickerController {
  StatsPickerController(this._ref);

  final Ref _ref;

  Bridge get _bridge => _ref.read(bridgeProvider);

  /// Picks listening-history files to import (multi-select; empty = cancelled).
  Future<List<String>> pickHistoryFiles() =>
      _pick(_bridge.pickListenHistoryFiles);

  /// Picks the destination for a listening-history export (null = cancelled).
  Future<String?> pickExportFile({required bool csv}) => _pick(
    () => _bridge.pickListenExportFile(
      csv ? 'azurose-listens.csv' : 'azurose-listens.jsonl',
      csv: csv,
    ),
  );

  Future<T> _pick<T>(Future<T> Function() action) async {
    try {
      return await action();
    } on Object catch (error) {
      if (isFolderPickerUnavailable(error)) {
        throw const PickerUnavailable();
      }
      rethrow;
    }
  }
}

/// The Stats page's native file-picker controller.
final Provider<StatsPickerController> statsPickerControllerProvider =
    Provider<StatsPickerController>(
      StatsPickerController.new,
      retry: (int retryCount, Object error) => null,
      name: 'statsPicker',
    );
