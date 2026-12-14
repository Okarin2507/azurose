/// Capability-driven hiding (UX_SPEC §2.7, §6.3): Linux-only rows, the integrations
/// group and the YTM rows (P10) are absent — from the page and from search — where the
/// host cannot use them.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/pump_app.dart';

void main() {
  testWidgets('on Android the Linux groups and rows are hidden', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      capabilities: const PlatformCapabilities(HostOs.android),
    );
    containerOf(tester).read(routerProvider).go('/settings');
    await tester.pumpAndSettle();

    // Groups that cannot apply are not in the list at all.
    expect(find.text('Integrations'), findsNothing);
    expect(find.text('Advanced'), findsNothing);
    expect(find.text('Audio output'), findsNothing);
    expect(find.text('Playback'), findsWidgets);

    // Nor in search: hidden rows are not indexed.
    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'gpu',
    );
    await tester.pumpAndSettle();
    expect(find.textContaining('Graphics processor'), findsNothing);

    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'tray',
    );
    await tester.pumpAndSettle();
    expect(find.text('Show a tray icon'), findsNothing);
  });

  testWidgets('on Linux the direct-output rows render', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1920, 1080));
    containerOf(tester).read(routerProvider).go('/settings/audio');
    await tester.pumpAndSettle();

    expect(find.text('Output device'), findsWidgets);
    expect(find.text('Volume keys with direct output'), findsWidgets);
  });

  testWidgets('no YouTube Music setting is reachable before P10', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1920, 1080));
    containerOf(tester).read(routerProvider).go('/settings/online');
    await tester.pumpAndSettle();
    expect(find.textContaining('YouTube'), findsNothing);

    await tester.enterText(
      find.widgetWithText(TextField, 'Search settings'),
      'youtube',
    );
    await tester.pumpAndSettle();
    expect(find.text('No settings match “youtube”'), findsOneWidget);
  });
}
