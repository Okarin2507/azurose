/// The global keyboard map (UX_SPEC §9): the transport arrows, `/`, Ctrl+F and the text-field
/// rule that keeps typing out of the transport.
library;

import 'package:azurose/features/search/application/search_focus.dart';
import 'package:azurose/features/search/search.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

Future<void> _press(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool control = false,
  bool shift = false,
  bool alt = false,
}) async {
  if (control) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  }
  if (shift) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (alt) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
  }
  await tester.sendKeyEvent(key);
  if (alt) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  }
  if (shift) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (control) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  }
  await tester.pumpAndSettle();
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

void main() {
  testWidgets('Space toggles playback from the shell', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.space);

    expect(_calls(bridge, 'togglePlayPause'), hasLength(1));
  });

  testWidgets('the plain and Ctrl arrow keys reach the transport', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.arrowRight);
    expect(_calls(bridge, 'next'), hasLength(1), reason: '→ is tier 1');

    await _press(tester, LogicalKeyboardKey.arrowLeft);
    expect(_calls(bridge, 'previous'), hasLength(1), reason: '← is tier 1');

    await _press(tester, LogicalKeyboardKey.arrowRight, control: true);
    expect(_calls(bridge, 'next'), hasLength(2), reason: 'Ctrl+→ is tier 2');

    await _press(tester, LogicalKeyboardKey.arrowLeft, control: true);
    expect(
      _calls(bridge, 'previous'),
      hasLength(2),
      reason: 'Ctrl+← is tier 2',
    );
  });

  testWidgets('Shift+arrow seeks instead of skipping', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );

    await _press(tester, LogicalKeyboardKey.arrowRight, shift: true);

    expect(_calls(bridge, 'next'), isEmpty);
    expect(_calls(bridge, 'seek'), hasLength(1));
  });

  testWidgets('the plain slash opens Search', (WidgetTester tester) async {
    await pumpApp(tester, size: const Size(1000, 800));

    await _press(tester, LogicalKeyboardKey.slash);

    expect(find.byType(SearchPage), findsOneWidget);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      'search',
      reason: 'the destination focuses its field',
    );
  });

  testWidgets('typing keeps the transport, Space and slash out of the shell', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    await _press(tester, LogicalKeyboardKey.keyF, control: true);
    expect(find.byType(SearchPage), findsOneWidget);
    final int requests = containerOf(tester).read(searchFocusProvider);

    await _press(tester, LogicalKeyboardKey.slash);
    await _press(tester, LogicalKeyboardKey.arrowRight);
    await _press(tester, LogicalKeyboardKey.arrowLeft);
    await _press(tester, LogicalKeyboardKey.space);

    expect(
      containerOf(tester).read(searchFocusProvider),
      requests,
      reason: '`/` must not fire while the search field has focus',
    );
    expect(_calls(bridge, 'next'), isEmpty);
    expect(_calls(bridge, 'previous'), isEmpty);
    expect(_calls(bridge, 'togglePlayPause'), isEmpty);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      'search',
      reason: 'the field keeps the focus',
    );

    // Ctrl+F is tier 2 and still works from inside the field.
    await _press(tester, LogicalKeyboardKey.keyF, control: true);
    expect(containerOf(tester).read(searchFocusProvider), requests + 1);
  });
}
