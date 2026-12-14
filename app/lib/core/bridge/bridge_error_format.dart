/// Formatting a bridge failure for the clipboard (UX_SPEC §8.1 S2, §8.2).
///
/// The generated `BridgeError` has no `toString`, so `error.toString()` in a
/// "Copy details" action would copy `Instance of 'BridgeError'`. This picks
/// the stable code and the human message apart instead: `code: message`,
/// plus the library file path for a `libraryUnavailable` failure when the
/// caller knows the app directory (§8.1: "the file path in a copyable
/// detail"). Lives in `core/bridge` because only that layer may name the
/// generated error type (§3.8 Dart rule 1).
library;

import 'package:azurose/core/bridge/bridge_models.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;

/// The library file path inside [info]'s app directory, or null without one.
String? libraryPathFor(BridgeInfo? info) =>
    info == null ? null : '${info.appDir}/library.json';

/// The copyable text for a bridge [error]: `code: message`, with
/// [libraryPath] appended for library-unavailable failures that do not
/// already name it. Non-bridge errors fall back to their own `toString`.
String formatBridgeError(Object error, {String? libraryPath}) {
  if (error is rust_engine.BridgeError) {
    final String text = '${error.code.name}: ${error.message}';
    if (error.code == rust_engine.BridgeErrorCode.libraryUnavailable &&
        libraryPath != null &&
        libraryPath.isNotEmpty &&
        !error.message.contains(libraryPath)) {
      return '$text\n$libraryPath';
    }
    return text;
  }
  return error.toString();
}

/// Whether [error] is the folder-picker-unavailable failure (no FileChooser
/// portal), which the UI must not present as a retryable generic failure.
bool isFolderPickerUnavailable(Object error) =>
    error is rust_engine.BridgeError &&
    error.code == rust_engine.BridgeErrorCode.folderPickerUnavailable;
