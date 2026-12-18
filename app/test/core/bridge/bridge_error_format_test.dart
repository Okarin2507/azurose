/// The copyable bridge-error detail (WP5.13 review, UX_SPEC §8.1 S2/§8.2):
/// `code: message`, the library path for library failures, and never
/// `Instance of 'BridgeError'`.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('a generated BridgeError formats as code: message', () {
    const rust_engine.BridgeError error = rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.queryFailed,
      message: 'the query task failed (see native-error.log)',
    );
    expect(
      formatBridgeError(error),
      'queryFailed: the query task failed (see native-error.log)',
    );
  });

  test('libraryUnavailable appends the library path once', () {
    const rust_engine.BridgeError error = rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.libraryUnavailable,
      message: 'library.json is unreadable',
    );
    expect(
      formatBridgeError(error, libraryPath: '/tmp/app/library.json'),
      'libraryUnavailable: library.json is unreadable\n/tmp/app/library.json',
    );
    // Already named in the message: no duplicate line.
    const rust_engine.BridgeError named = rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.libraryUnavailable,
      message: 'cannot read /tmp/app/library.json',
    );
    expect(
      formatBridgeError(named, libraryPath: '/tmp/app/library.json'),
      'libraryUnavailable: cannot read /tmp/app/library.json',
    );
    // No path known: just code + message.
    expect(
      formatBridgeError(error),
      'libraryUnavailable: library.json is unreadable',
    );
  });

  test('non-bridge errors keep their own toString', () {
    expect(formatBridgeError(StateError('boom')), 'Bad state: boom');
  });

  test('the folder-picker code is recognized', () {
    const rust_engine.BridgeError unavailable = rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.folderPickerUnavailable,
      message: 'no FileChooser portal',
    );
    const rust_engine.BridgeError other = rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.internal,
      message: 'no FileChooser portal',
    );
    expect(isFolderPickerUnavailable(unavailable), isTrue);
    expect(isFolderPickerUnavailable(other), isFalse);
    expect(isFolderPickerUnavailable(StateError('x')), isFalse);
  });

  test('YouTube Music codes format with their stable names', () {
    const Map<rust_engine.BridgeErrorCode, String> codes =
        <rust_engine.BridgeErrorCode, String>{
          rust_engine.BridgeErrorCode.ytmDisabled: 'ytmDisabled',
          rust_engine.BridgeErrorCode.ytmNotSignedIn: 'ytmNotSignedIn',
          rust_engine.BridgeErrorCode.ytmAuthExpired: 'ytmAuthExpired',
          rust_engine.BridgeErrorCode.ytmOffline: 'ytmOffline',
          rust_engine.BridgeErrorCode.ytmUnsupported: 'ytmUnsupported',
        };
    for (final MapEntry<rust_engine.BridgeErrorCode, String> entry
        in codes.entries) {
      final rust_engine.BridgeError error = rust_engine.BridgeError(
        code: entry.key,
        message: 'message',
      );
      expect(formatBridgeError(error), '${entry.value}: message');
    }
  });

  test('libraryPathFor joins the app directory', () {
    expect(libraryPathFor(null), isNull);
    expect(
      libraryPathFor(
        const BridgeInfo(
          appDir: '/tmp/app',
          backend: BridgeBackend.silent,
          reused: false,
        ),
      ),
      '/tmp/app/library.json',
    );
  });
}
