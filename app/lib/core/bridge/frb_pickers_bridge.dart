/// The portal picker side of the frb bridge (WP5.8): the generated pickers in
/// `src/rust/api/pickers.dart`, mapped to plain paths. Cancelling returns an empty list /
/// null; a missing portal surfaces as the generated folder-picker-unavailable error, which
/// the settings controller turns into a typed-path fallback.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/pickers.dart' as rust;

/// The picker methods of `FrbBridge`.
mixin FrbPickersBridge implements Bridge {
  @override
  Future<List<String>> pickMusicFiles() => rust.pickMusicFiles();

  @override
  Future<String?> pickPlaylistImportFile() => rust.pickPlaylistImportFile();

  @override
  Future<String?> pickBackupExportFile(String suggestedName) =>
      rust.pickBackupExportFile(suggestedName: suggestedName);

  @override
  Future<String?> pickPlaylistExportFile(
    String suggestedName, {
    required bool isZip,
  }) => rust.pickPlaylistExportFile(suggestedName: suggestedName, isZip: isZip);

  @override
  Future<List<String>> pickListenHistoryFiles() =>
      rust.pickListenHistoryFiles();

  @override
  Future<String?> pickListenExportFile(
    String suggestedName, {
    required bool csv,
  }) => rust.pickListenExportFile(suggestedName: suggestedName, csv: csv);

  @override
  Future<String?> pickPeqImportFile() => rust.pickPeqImportFile();

  @override
  Future<String?> pickPeqExportFile(String suggestedName) =>
      rust.pickPeqExportFile(suggestedName: suggestedName);

  @override
  Future<String?> pickCoverImage() => rust.pickCoverImage();
}
