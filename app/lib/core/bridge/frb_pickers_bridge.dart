/// The file-picker side of the frb bridge (WP5.8): the generated portal pickers in
/// `src/rust/api/pickers.dart` on Linux, the Kotlin document picker on Android, or the
/// Swift document picker on iOS (WP9.6). Cancelling returns an empty list / null; a missing
/// portal/plugin surfaces as a folder-picker-unavailable error, which the settings
/// controller turns into a typed-path fallback.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/platform/android_pickers.dart';
import 'package:azurose/core/platform/android_platform.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose/core/platform/ios_pickers.dart';
import 'package:azurose/core/platform/ios_platform.dart';
import 'package:azurose/src/rust/api/pickers.dart' as rust;

/// The picker methods of `FrbBridge`.
mixin FrbPickersBridge implements Bridge {
  HostOs get _hostOs => HostOs.detect();

  @override
  Future<List<String>> pickMusicFiles() => switch (_hostOs) {
    HostOs.android => pickAndroidDocuments(AndroidDocumentKind.audio),
    _ => rust.pickMusicFiles(),
  };

  @override
  Future<String?> pickPlaylistImportFile() => switch (_hostOs) {
    HostOs.ios => pickIosDocument(IosDocumentKind.playlist),
    HostOs.android => pickAndroidDocument(AndroidDocumentKind.playlist),
    _ => rust.pickPlaylistImportFile(),
  };

  @override
  Future<String?> pickBackupExportFile(String suggestedName) =>
      switch (_hostOs) {
        HostOs.ios => pickIosExportFile(suggestedName),
        HostOs.android => pickAndroidExportFile(
          suggestedName,
          mimeType: 'application/zip',
        ),
        _ => rust.pickBackupExportFile(suggestedName: suggestedName),
      };

  @override
  Future<String?> pickPlaylistExportFile(
    String suggestedName, {
    required bool isZip,
  }) => switch (_hostOs) {
    HostOs.ios => pickIosExportFile(suggestedName),
    HostOs.android => pickAndroidExportFile(
      suggestedName,
      mimeType: isZip ? 'application/zip' : 'audio/x-mpegurl',
    ),
    _ => rust.pickPlaylistExportFile(
      suggestedName: suggestedName,
      isZip: isZip,
    ),
  };

  @override
  Future<List<String>> pickListenHistoryFiles() => switch (_hostOs) {
    HostOs.ios => pickIosDocuments(IosDocumentKind.history),
    HostOs.android => pickAndroidDocuments(AndroidDocumentKind.history),
    _ => rust.pickListenHistoryFiles(),
  };

  @override
  Future<String?> pickListenExportFile(
    String suggestedName, {
    required bool csv,
  }) => switch (_hostOs) {
    HostOs.ios => pickIosExportFile(suggestedName),
    HostOs.android => pickAndroidExportFile(
      suggestedName,
      mimeType: csv ? 'text/csv' : 'application/x-ndjson',
    ),
    _ => rust.pickListenExportFile(suggestedName: suggestedName, csv: csv),
  };

  @override
  Future<String?> pickPeqImportFile() => switch (_hostOs) {
    HostOs.ios => pickIosDocument(IosDocumentKind.peq),
    HostOs.android => pickAndroidDocument(AndroidDocumentKind.peq),
    _ => rust.pickPeqImportFile(),
  };

  @override
  Future<String?> pickPeqExportFile(String suggestedName) => switch (_hostOs) {
    HostOs.ios => pickIosExportFile(suggestedName),
    HostOs.android => pickAndroidExportFile(
      suggestedName,
      mimeType: 'text/plain',
    ),
    _ => rust.pickPeqExportFile(suggestedName: suggestedName),
  };

  @override
  Future<String?> pickCoverImage() => switch (_hostOs) {
    HostOs.ios => pickIosDocument(IosDocumentKind.image),
    HostOs.android => pickAndroidDocument(AndroidDocumentKind.image),
    _ => rust.pickCoverImage(),
  };
}
