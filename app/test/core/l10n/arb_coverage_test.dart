/// The Vietnamese catalogue (WP5.17, D-24(10)): every English message has a
/// Vietnamese translation, with the same placeholders, and an unknown or extra key
/// fails here instead of shipping as an English string in a Vietnamese UI.
///
/// `flutter gen-l10n` does not fail on an untranslated message (it falls back to the
/// template), so this test is the guard for the "every string" requirement.
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

/// The placeholder names of an ICU [message], e.g. `{count}` or `{count, plural, …}`.
Set<String> _placeholders(String message) =>
    RegExp(r'\{([a-zA-Z_][a-zA-Z0-9_]*)(?=[,}])')
        .allMatches(message)
        .map((RegExpMatch match) => match.group(1)!)
        .toSet();

Map<String, dynamic> _read(String path) =>
    jsonDecode(File(path).readAsStringSync()) as Map<String, dynamic>;

/// The messages of [arb], without the `@`-prefixed metadata.
Map<String, String> _messages(Map<String, dynamic> arb) => <String, String>{
  for (final MapEntry<String, dynamic> entry in arb.entries)
    if (!entry.key.startsWith('@')) entry.key: entry.value as String,
};

void main() {
  const String templatePath = 'lib/core/l10n/app_en.arb';
  const String vietnamesePath = 'lib/core/l10n/app_vi.arb';

  test('app_vi.arb translates every app_en.arb message', () {
    final Map<String, String> english = _messages(_read(templatePath));
    final Map<String, dynamic> vietnameseArb = _read(vietnamesePath);
    final Map<String, String> vietnamese = _messages(vietnameseArb);

    expect(vietnameseArb['@@locale'], 'vi');
    expect(
      vietnamese.keys.toSet().difference(english.keys.toSet()),
      isEmpty,
      reason: 'a key that the template does not declare would never be shown',
    );
    expect(
      english.keys.toSet().difference(vietnamese.keys.toSet()),
      isEmpty,
      reason: 'every message needs a Vietnamese translation',
    );
    for (final String key in english.keys) {
      expect(
        _placeholders(vietnamese[key]!),
        _placeholders(english[key]!),
        reason:
            'the translation of "$key" must keep every ICU placeholder '
            '(and add none)',
      );
    }
  });
}
