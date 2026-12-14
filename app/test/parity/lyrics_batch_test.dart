/// WP5.11 parity: the O6 lyrics batch fetch (Appendix B "batch fetch").
///
/// The dialog starts from the configured library folders and sends targets,
/// save mode and the skip switch to the engine. WP5.6 shipped it without a
/// widget test.
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets('the batch starts over the library folders with its options', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    bridge.appSettings = bridge.appSettings.copyWith(
      libraryFolders: const <String>['/music'],
    );
    containerOf(tester).read(routerProvider).go('/settings/online');
    await tester.pumpAndSettle();

    final Finder fetch = find.widgetWithText(FilledButton, 'Fetch lyrics…');
    await tester.ensureVisible(fetch);
    await tester.pumpAndSettle();
    await tester.tap(fetch);
    await tester.pumpAndSettle();

    expect(find.text('Fetch lyrics for the library'), findsOneWidget);
    expect(find.text('/music'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Start'));
    await tester.pumpAndSettle();

    final List<BridgeCall> started = _calls(bridge, 'startLyricsBatch');
    expect(started, hasLength(1));
    expect(started.single.argument, '<1:sidecarLrc>');
  });
}
