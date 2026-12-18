/// Settings top search (UX_SPEC §4.8, pain point 1): live-filters to the real controls
/// across groups, prefixes each result with its group, Esc clears, no-hit state speaks.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_group_section.dart';
import 'package:flutter/services.dart' show LogicalKeyboardKey;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

Future<FakeBridge> _openSettings(WidgetTester tester) async {
  final FakeBridge bridge = await pumpApp(tester, size: const Size(1920, 1080));
  containerOf(tester).read(routerProvider).go('/settings');
  await tester.pumpAndSettle();
  return bridge;
}

void main() {
  testWidgets(
    'typing a setting name shows its real control with the group prefix',
    (WidgetTester tester) async {
      await _openSettings(tester);

      // The wide destination opens focused on the search field, browsing Playback.
      expect(find.text('Crossfade'), findsOneWidget);
      expect(find.widgetWithText(TextField, 'Search settings'), findsOneWidget);

      await tester.enterText(
        find.widgetWithText(TextField, 'Search settings'),
        'tray',
      );
      await tester.pumpAndSettle();

      expect(find.text('Show a tray icon'), findsWidgets);
      expect(find.textContaining('Integrations'), findsWidgets);
      // Playback's rows are gone: the result replaced the detail, it is not a link list.
      expect(find.text('Crossfade'), findsNothing);
    },
  );

  testWidgets('the wide detail column is capped at 880 dp and headed', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);

    expect(find.text('Playback'), findsWidgets);
    expect(
      tester.getSize(find.byType(SettingsGroupSection).first).width,
      closeTo(880, 0.5),
      reason: 'iced 1.0 MAX_SETTINGS_WIDTH keeps wide rows readable',
    );
    expect(
      find.ancestor(
        of: find.byType(SettingsGroupSection).first,
        matching: find.byType(Card),
      ),
      findsWidgets,
    );
  });

  testWidgets('a query with no hits says so by name', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'zzzznope',
    );
    await tester.pumpAndSettle();
    expect(find.text('No settings match “zzzznope”'), findsOneWidget);
  });

  testWidgets('Esc clears the query and returns to browsing', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'tray',
    );
    await tester.pumpAndSettle();
    expect(find.text('Show a tray icon'), findsWidgets);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();

    expect(find.text('Crossfade'), findsOneWidget);
  });

  testWidgets('tapping a group while searching clears the query', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'tray',
    );
    await tester.pumpAndSettle();
    expect(find.text('Show a tray icon'), findsWidgets);

    await tester.tap(find.text('Playback').first);
    await tester.pumpAndSettle();

    // Back to browsing that group, with the field cleared.
    expect(find.text('Crossfade'), findsOneWidget);
    final TextField field = tester.widget<TextField>(
      find.widgetWithText(TextField, 'Search settings'),
    );
    expect(field.controller?.text, isEmpty);
  });

  testWidgets('search jumps across groups by keyword, not only title', (
    WidgetTester tester,
  ) async {
    await _openSettings(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'loudness',
    );
    await tester.pumpAndSettle();
    expect(find.text('ReplayGain'), findsWidgets);
    expect(find.textContaining('Playback'), findsWidgets);
  });

  testWidgets('a filtered Audio output result does not re-query devices', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openSettings(tester);
    bridge.calls.clear();

    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'output device',
    );
    await tester.pumpAndSettle();

    expect(find.text('Output device'), findsWidgets);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'refreshDevices'),
      isEmpty,
      reason: 'only opening the whole group refreshes the device list',
    );

    // Opening the whole group still does.
    containerOf(tester).read(routerProvider).go('/settings/audio');
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'refreshDevices'),
      hasLength(1),
    );
  });
}
