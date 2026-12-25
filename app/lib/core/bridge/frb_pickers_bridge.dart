/// The file-picker side of the frb bridge (WP5.8): the generated portal pickers in
/// `src/rust/api/pickers.dart`, mapped to plain paths, or the Swift document picker on iOS
/// (WP9.6). Cancelling returns an empty list / null; a missing portal surfaces as the generated
/// folder-picker-unavailable error, which the settings controller turns into a typed-path
/// fallback.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_pickers.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:azurose/src/rust/api/pickers.dart' as rust;

/// The picker methods of `FrbBridge`.
mixin FrbPickersBridge implements Bridge {
  bool get _isIos => HostOs.detect() == HostOs.ios;

  @override
  Future<List<String>> pickMusicFiles() => rust.pickMusicFiles();

  @override
  Future<String?> pickPlaylistImportFile() => _isIos
      ? pickIosDocument(IosDocumentKind.playlist)
      : rust.pickPlaylistImportFile();

  @override
  Future<String?> pickBackupExportFile(String suggestedName) => _isIos
      ? pickIosExportFile(suggestedName)
      : rust.pickBackupExportFile(suggestedName: suggestedName);

  @override
  Future<String?> pickPlaylistExportFile(
    String suggestedName, {
    required bool isZip,
  }) => _isIos
      ? pickIosExportFile(suggestedName)
      : rust.pickPlaylistExportFile(suggestedName: suggestedName, isZip: isZip);

  @override
  Future<List<String>> pickListenHistoryFiles() => _isIos
      ? pickIosDocuments(IosDocumentKind.history)
      : rust.pickListenHistoryFiles();

  @override
  Future<String?> pickListenExportFile(
    String suggestedName, {
    required bool csv,
  }) => _isIos
      ? pickIosExportFile(suggestedName)
      : rust.pickListenExportFile(suggestedName: suggestedName, csv: csv);

  @override
  Future<String?> pickPeqImportFile() =>
      _isIos ? pickIosDocument(IosDocumentKind.peq) : rust.pickPeqImportFile();

  @override
  Future<String?> pickPeqExportFile(String suggestedName) => _isIos
      ? pickIosExportFile(suggestedName)
      : rust.pickPeqExportFile(suggestedName: suggestedName);

  @override
  Future<String?> pickCoverImage() =>
      _isIos ? pickIosDocument(IosDocumentKind.image) : rust.pickCoverImage();
}
