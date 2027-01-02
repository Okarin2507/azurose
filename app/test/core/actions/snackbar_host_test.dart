/// The Undo snackbar host: one at a time, host timer, pause and lifecycle.
library;

import 'dart:ui' show PointerDeviceKind;

import 'package:azurose/core/actions/snackbar_host.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

Widget _app(Widget host) => MaterialApp(home: Scaffold(body: host));

Future<ProviderContainer> _pumpHost(
  WidgetTester tester, {
  double bottomInset = 96,
  Widget? host,
}) async {
  final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
  addTearDown(bridge.dispose);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
      child: _app(
        host ??
            ActionSnackBarHost(
              bottomInset: bottomInset,
              child: const SizedBox.expand(),
            ),
      ),
    ),
  );
  return ProviderScope.containerOf(
    tester.element(find.byType(ActionSnackBarHost)),
  );
}

void main() {
  testWidgets('shows the message with Undo above the player bar', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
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

    expect(find.text('Removed “First Light” from the queue'), findsOneWidget);
    expect(find.text('Undo'), findsOneWidget);
    final SnackBar bar = tester.widget<SnackBar>(find.byType(SnackBar));
    expect(bar.persist, isTrue);
    expect(bar.duration, const Duration(seconds: 6));
    expect(bar.dismissDirection, DismissDirection.none);

    await tester.tap(find.text('Undo'));
    await tester.pumpAndSettle();
    expect(undone, 1);
    expect(find.byType(SnackBar), findsNothing);
  });

  testWidgets('the host dismisses an Undo bar after six seconds', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    final ActionSnackBarService service = container.read(
      actionSnackBarProvider,
    );
    service.show(const SnackMessage(text: 'First', actionLabel: 'Undo'));
    await tester.pump();

    await tester.pump(const Duration(seconds: 5));
    expect(find.text('First'), findsOneWidget);
    await tester.pump(const Duration(seconds: 2));
    expect(find.text('First'), findsNothing);
  });

  testWidgets('hover pauses the host timer', (WidgetTester tester) async {
    final ProviderContainer container = await _pumpHost(tester);
    container
        .read(actionSnackBarProvider)
        .show(const SnackMessage(text: 'First'));
    await tester.pump();

    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: Offset.zero);
    await mouse.moveTo(tester.getCenter(find.text('First')));
    await tester.pump(const Duration(seconds: 6));
    expect(find.text('First'), findsOneWidget);

    await mouse.moveTo(const Offset(2, 2));
    await tester.pump(const Duration(seconds: 5));
    expect(find.text('First'), findsNothing);
  });

  testWidgets('focus on the action pauses the host timer', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    container
        .read(actionSnackBarProvider)
        .show(const SnackMessage(text: 'First', actionLabel: 'Undo'));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump(const Duration(seconds: 7));
    expect(find.text('First'), findsOneWidget);
  });

  testWidgets('dismissing a hovered bar does not pause the next one', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    final ActionSnackBarService service = container.read(
      actionSnackBarProvider,
    );
    service.show(const SnackMessage(text: 'First'));
    await tester.pump();

    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: Offset.zero);
    await mouse.moveTo(tester.getCenter(find.text('First')));
    await tester.pump();

    service.completed(service.current.value!);
    await tester.pump();
    await mouse.moveTo(const Offset(2, 2));
    await tester.pump();
    service.show(const SnackMessage(text: 'Second'));
    await tester.pump();

    await tester.pump(const Duration(seconds: 5));
    expect(find.text('Second'), findsNothing);
  });

  testWidgets('mouse exit while focused keeps the bar paused', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    container
        .read(actionSnackBarProvider)
        .show(const SnackMessage(text: 'First', actionLabel: 'Undo'));
    await tester.pump();

    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pump();

    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: Offset.zero);
    await mouse.moveTo(tester.getCenter(find.text('First')));
    await mouse.moveTo(const Offset(2, 2));
    await tester.pump(const Duration(seconds: 7));
    expect(find.text('First'), findsOneWidget);
  });

  testWidgets('an error is held while the window is unfocused', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    addTearDown(
      () => tester.binding.handleAppLifecycleStateChanged(
        AppLifecycleState.resumed,
      ),
    );
    container
        .read(actionSnackBarProvider)
        .show(const SnackMessage(text: 'Engine error', isError: true));
    await tester.pump();

    await tester.pump(const Duration(seconds: 10));
    expect(find.text('Engine error'), findsOneWidget);

    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump(const Duration(seconds: 5));
    expect(find.text('Engine error'), findsNothing);
  });

  testWidgets('UndoExpired dismisses the Undo snackbar', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    final FakeBridge bridge = container.read(bridgeProvider) as FakeBridge;
    container.read(projectionProvider);
    await tester.pump();
    container
        .read(actionSnackBarProvider)
        .show(
          const SnackMessage(
            text: 'Removed',
            actionLabel: 'Undo',
            isUndo: true,
            undoToken: 9,
          ),
        );
    await tester.pump();
    expect(find.text('Removed'), findsOneWidget);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 9,
          expiresAtMs: 1000,
        ),
      ),
    );
    await tester.pump();
    expect(container.read(undoAvailableProvider)?.token, 9);
    bridge.emit(const ProjectionEvent(seq: 3, undoExpiredToken: 9));
    await tester.pump();
    expect(find.text('Removed'), findsNothing);
  });

  testWidgets('a second message waits and remount shows the current one', (
    WidgetTester tester,
  ) async {
    final ProviderContainer container = await _pumpHost(tester);
    container
        .read(actionSnackBarProvider)
        .show(const SnackMessage(text: 'First'));
    container
        .read(actionSnackBarProvider)
        .show(const SnackMessage(text: 'Second'));
    await tester.pump();
    expect(find.text('First'), findsOneWidget);

    // Unmount the host: it must complete the visible message, not strand the
    // queue; remount must show the new current message.
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          bridgeProvider.overrideWithValue(
            FakeBridge(currentSnapshot: testSnapshot()),
          ),
        ],
        child: _app(const SizedBox.expand()),
      ),
    );
    expect(find.byType(SnackBar), findsNothing);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          bridgeProvider.overrideWithValue(
            FakeBridge(currentSnapshot: testSnapshot()),
          ),
        ],
        child: _app(const ActionSnackBarHost(child: SizedBox.expand())),
      ),
    );
    await tester.pump();
    expect(find.text('Second'), findsOneWidget);
  });
}
