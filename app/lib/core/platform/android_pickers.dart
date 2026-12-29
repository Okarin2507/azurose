/// The Android side of the bridge's file pickers.
///
/// The Rust pickers only exist on Linux (the desktop portal). On Android the document
/// picker lives in the Kotlin plugin (`AndroidDocumentPicker`), so the frb bridge asks
/// these functions instead and every screen that imports or exports a file works without
/// knowing the platform. A missing plugin throws [MissingPluginException], which
/// `isFolderPickerUnavailable` recognises.
library;

import 'package:azurose/core/platform/android_platform.dart';
import 'package:flutter/services.dart' show MissingPluginException;

/// Picks one document; null when the user cancelled.
Future<String?> pickAndroidDocument(AndroidDocumentKind kind) async =>
    (await _answer(AndroidPlatform.pickAndroidDocuments(kind))).firstOrNull;

/// Picks any number of documents; empty when the user cancelled.
Future<List<String>> pickAndroidDocuments(AndroidDocumentKind kind) =>
    _answer(AndroidPlatform.pickAndroidDocuments(kind, multiple: true));

/// Picks an export destination via `ACTION_CREATE_DOCUMENT` and returns the staging file
/// path that relays into the chosen SAF URI once written; null when the user cancelled.
Future<String?> pickAndroidExportFile(
  String name, {
  required String mimeType,
}) async => (await _answer(
  AndroidPlatform.pickAndroidExportFile(name, mimeType: mimeType),
)).firstOrNull;

/// Picks one SAF music folder; empty when the user cancelled.
Future<List<String>> pickAndroidFolders() =>
    _answer(AndroidPlatform.pickAndroidMusicFolder());

Future<List<String>> _answer(Future<List<String>?> pick) async =>
    await pick ?? (throw MissingPluginException('no Android document picker'));
