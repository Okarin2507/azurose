/// The Undo snackbar host: one at a time, above the player bar, live region.
library;

import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

void main() {
  testWidgets('shows the message with Undo above the player bar', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);
    await tester.pumpWidget(
      ProviderScope(
        overrides: [bridgeProvider.overrideWithValue(bridge)],
        child: const MaterialApp(
          home: Scaffold(
            body: ActionSnackBarHost(bottomInset: 96, child: SizedBox.expand()),
          ),
        ),
      ),
    );
    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(ActionSnackBarHost)),
    );
    final ActionSnackBarService service = container.read(
      actionSnackBarProvider,
    );
    int undone = 0;

    service.show(
      SnackMessage(
        text: 'Removed “First Light” from the queue',
        actionLabel: 'Undo',
        onAction: () => undone++,
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.text('Removed “First Light” from the queue'), findsOneWidget);
    expect(find.text('Undo'), findsOneWidget);
    final SnackBar bar = tester.widget<SnackBar>(find.byType(SnackBar));
    expect(bar.margin, const EdgeInsets.fromLTRB(16, 0, 16, 96));
    expect(bar.duration, const Duration(seconds: 6));

    await tester.tap(find.text('Undo'));
    await tester.pumpAndSettle();
    expect(undone, 1);
  });

  testWidgets('a second message waits for the first', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);
    await tester.pumpWidget(
      ProviderScope(
        overrides: [bridgeProvider.overrideWithValue(bridge)],
        child: const MaterialApp(
          home: Scaffold(body: ActionSnackBarHost(child: SizedBox.expand())),
        ),
      ),
    );
    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(ActionSnackBarHost)),
    );
    final ActionSnackBarService service = container.read(
      actionSnackBarProvider,
    );

    service.show(const SnackMessage(text: 'First'));
    service.show(const SnackMessage(text: 'Second'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.text('First'), findsOneWidget);
    expect(find.text('Second'), findsNothing);

    // The 4 s timer dismisses the first; the host then advances the queue.
    await tester.pump(const Duration(seconds: 5));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Second'), findsOneWidget);
  });
}
