/// About (UX_SPEC §6.2 group 11, §9): version, EUPL-1.2 license, the official licenses
/// page, and the keyboard shortcuts reference table.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/pump_app.dart';

void main() {
  testWidgets('About opens the one searchable shortcuts sheet', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1920, 1080));
    containerOf(tester).read(routerProvider).go('/settings/about');
    await tester.pumpAndSettle();

    expect(find.text('Version 1.0.0'), findsOneWidget);
    expect(find.text('EUPL-1.2'), findsOneWidget);

    // WP5.6/O10: About opens the sheet instead of duplicating the table.
    expect(find.text('Keyboard shortcuts'), findsOneWidget);
    await tester.tap(find.text('Keyboard shortcuts'));
    await tester.pumpAndSettle();
    expect(find.byType(ShortcutsDialog), findsOneWidget);
    expect(find.text('Ctrl+F / /'), findsOneWidget);
    expect(find.text('Focus search'), findsOneWidget);
    expect(find.text('Space / Ctrl+Space'), findsOneWidget);
    expect(find.text('Play or pause'), findsOneWidget);
    expect(find.text('Global'), findsOneWidget);
    expect(find.text('Playback'), findsWidgets);
  });

  testWidgets('the licenses row opens the official license page', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1920, 1080));
    containerOf(tester).read(routerProvider).go('/settings/about');
    await tester.pumpAndSettle();

    await tester.tap(find.text('Open source licenses'));
    await tester.pumpAndSettle();

    expect(find.byType(LicensePage), findsOneWidget);
    expect(find.text('Azurose'), findsWidgets);
  });
}
