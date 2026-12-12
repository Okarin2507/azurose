import 'dart:io';

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// Parses `tool/symbols.txt`: `name codepoint` lines, `#` comments.
Map<String, int> _declaredSymbols() {
  final Map<String, int> symbols = <String, int>{};
  for (final String raw in File('tool/symbols.txt').readAsLinesSync()) {
    final String line = raw.trim();
    if (line.isEmpty || line.startsWith('#')) {
      continue;
    }
    final List<String> parts = line.split(RegExp(r'\s+'));
    expect(parts, hasLength(2), reason: 'bad line in tool/symbols.txt: $raw');
    symbols[parts[0]] = int.parse(parts[1], radix: 16);
  }
  return symbols;
}

void main() {
  test('AzuroseIcons matches tool/symbols.txt exactly', () {
    final Map<String, int> declared = _declaredSymbols();

    expect(AzuroseIcons.all.keys.toSet(), declared.keys.toSet());
    for (final MapEntry<String, int> symbol in declared.entries) {
      final IconData icon = AzuroseIcons.all[symbol.key]!;
      expect(
        icon.codePoint,
        symbol.value,
        reason: 'codepoint of ${symbol.key}',
      );
    }
  });

  test('every icon points at the bundled Material Symbols family', () {
    for (final IconData icon in AzuroseIcons.all.values) {
      expect(icon.fontFamily, 'MaterialSymbolsRounded');
      expect(icon.fontPackage, 'azurose_ui');
    }
  });

  test('the bundled font files exist', () {
    for (final String path in <String>[
      'fonts/material_symbols/MaterialSymbolsRounded.ttf',
      'fonts/roboto/Roboto-Regular.ttf',
      'fonts/roboto/Roboto-Medium.ttf',
    ]) {
      expect(File(path).existsSync(), isTrue, reason: '$path is missing');
    }
  });
}
