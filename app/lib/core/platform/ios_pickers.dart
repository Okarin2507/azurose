/// The iOS side of the bridge's file pickers (WP9.6).
///
/// The Rust pickers only exist on Linux (the desktop portal). On iOS the document picker lives in
/// the Swift plugin, so the frb bridge asks these functions instead and every screen that picks
/// or saves a file works without knowing the platform. A missing plugin throws
/// [MissingPluginException], which `isFolderPickerUnavailable` recognises.
library;

import 'package:azurose/core/platform/ios_platform.dart';
import 'package:flutter/services.dart' show MissingPluginException;

/// Picks one document; null when the user cancelled.
Future<String?> pickIosDocument(IosDocumentKind kind) async =>
    (await _answer(IosPlatform.pickIosDocuments(kind))).firstOrNull;

/// Picks any number of documents; empty when the user cancelled.
Future<List<String>> pickIosDocuments(IosDocumentKind kind) =>
    _answer(IosPlatform.pickIosDocuments(kind, multiple: true));

/// Picks the folder an export goes to and returns the path of the new file in it; null when the
/// user cancelled. The file gets a number when [name] is taken, so an export never overwrites.
Future<String?> pickIosExportFile(String name) async =>
    (await _answer(IosPlatform.pickIosExportFile(name))).firstOrNull;

/// Picks music folders; empty when the user cancelled.
Future<List<String>> pickIosFolders() =>
    _answer(IosPlatform.pickIosMusicFolders());

Future<List<String>> _answer(Future<List<String>?> pick) async =>
    await pick ?? (throw MissingPluginException('no iOS document picker'));
