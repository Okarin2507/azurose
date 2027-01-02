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

import 'package:azurose/core/bridge/models/bridge_models.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:flutter/services.dart' show MissingPluginException;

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
/// portal, or no iOS plugin), which the UI must not present as a retryable
/// generic failure.
bool isFolderPickerUnavailable(Object error) =>
    error is MissingPluginException ||
    error is rust_engine.BridgeError &&
        error.code == rust_engine.BridgeErrorCode.folderPickerUnavailable;

/// The YouTube Music bridge failure classes the UI can act on (WP10.2c).
///
/// Features never import the generated `BridgeErrorCode` directly (§3.8 rule 1);
/// they map a thrown error through [ytmBridgeErrorKind] and switch on this enum.
enum YtmBridgeErrorKind {
  disabled,
  notSignedIn,
  authExpired,
  offline,
  unsupported,
  cancelled,
  other,
}

/// Classifies [error] into the YouTube Music failure vocabulary.
YtmBridgeErrorKind ytmBridgeErrorKind(Object error) {
  if (error is! rust_engine.BridgeError) {
    return YtmBridgeErrorKind.other;
  }
  return switch (error.code) {
    rust_engine.BridgeErrorCode.ytmDisabled => YtmBridgeErrorKind.disabled,
    rust_engine.BridgeErrorCode.ytmNotSignedIn =>
      YtmBridgeErrorKind.notSignedIn,
    rust_engine.BridgeErrorCode.ytmAuthExpired =>
      YtmBridgeErrorKind.authExpired,
    rust_engine.BridgeErrorCode.ytmOffline => YtmBridgeErrorKind.offline,
    rust_engine.BridgeErrorCode.ytmUnsupported =>
      YtmBridgeErrorKind.unsupported,
    rust_engine.BridgeErrorCode.queryCancelled => YtmBridgeErrorKind.cancelled,
    _ => YtmBridgeErrorKind.other,
  };
}
