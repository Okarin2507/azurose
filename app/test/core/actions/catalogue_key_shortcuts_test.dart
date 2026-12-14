/// The reusable catalogue-key wrapper (WP5.9 review round 1): chords fire on
/// the item's own focus node, never on a focused child button or checkbox.
library;

import 'package:azurose/core/actions/catalogue_key_shortcuts.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

void main() {
  testWidgets('chords ignore a focused child control', (
    WidgetTester tester,
  ) async {
    int fired = 0;
    final FocusNode itemNode = FocusNode(debugLabel: 'item');
    final FocusNode childNode = FocusNode(debugLabel: 'child');
    addTearDown(itemNode.dispose);
    addTearDown(childNode.dispose);

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: CatalogueKeyShortcuts(
            onAddToFavorites: () => fired++,
            child: Focus(
              focusNode: itemNode,
              child: Column(
                children: <Widget>[
                  const SizedBox(width: 200, height: 40),
                  Focus(
                    focusNode: childNode,
                    child: const SizedBox(width: 40, height: 40),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    itemNode.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.keyL);
    expect(fired, 1, reason: 'the item node owns the chord');

    childNode.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.keyL);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    expect(fired, 1, reason: 'a child control keeps its own keys');
  });
}
