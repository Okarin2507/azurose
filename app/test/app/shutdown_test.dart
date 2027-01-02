/// Clean exit (B1/I1) and the disconnect surface: `WindowCommand(Quit)` and `ShutdownComplete`
/// must reach Dart, and a window close must wait for the engine's flush before it exits.
library;

import 'dart:ui' show AppExitResponse;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/widgets/state_message.dart';
import 'package:azurose/features/library/library.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

/// Records the app's quit request (`SystemNavigator.pop`); the test never kills its own process.
final class _ExitRecorder {
  int exits = 0;
}

_ExitRecorder _mockExit(WidgetTester tester) {
  final _ExitRecorder recorder = _ExitRecorder();
  tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
    SystemChannels.platform,
    (MethodCall call) async {
      if (call.method == 'SystemNavigator.pop') {
        recorder.exits++;
        return <String, Object?>{'response': 'exit'};
      }
      return null;
    },
  );
  addTearDown(
    () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      null,
    ),
  );
  return recorder;
}

void main() {
  testWidgets('a stopped-first stream exits without the retry surface', (
    WidgetTester tester,
  ) async {
    final _ExitRecorder exits = _mockExit(tester);
    await pumpApp(tester, size: const Size(1000, 800), startsStopped: true);
    expect(
      find.byType(StateMessage),
      findsNothing,
      reason: 'a clean engine stop is not the retry surface',
    );
    await tester.pump(const Duration(milliseconds: 100));
    await tester.pump();
    expect(exits.exits, 1, reason: 'the shutdown observer exits the app');
  });

  testWidgets(
    'a quit request stops the engine, then exits on ShutdownComplete',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
      );
      final _ExitRecorder exits = _mockExit(tester);

      bridge.emit(const ProjectionEvent(seq: 2, quitRequested: true));
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'shutdown'), hasLength(1));
      expect(exits.exits, 0, reason: 'never exit before the engine flushed');

      bridge.emit(const ProjectionEvent(seq: 3, engineStopped: true));
      await tester.pumpAndSettle();
      // The app waits one frame plus the raster settle delay before SystemNavigator.pop (I12).
      await tester.pump(const Duration(milliseconds: 100));
      await tester.pumpAndSettle();
      expect(exits.exits, 1, reason: 'ShutdownComplete is the exit point');
    },
  );

  testWidgets(
    'an app-initiated quit waits for the last raster before popping',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
      );
      final _ExitRecorder exits = _mockExit(tester);

      bridge.emit(const ProjectionEvent(seq: 2, engineStopped: true));
      await tester.pump();
      await tester.pump();
      expect(exits.exits, 0, reason: 'the GTK view is still being rasterised');

      await tester.pump(const Duration(milliseconds: 99));
      expect(exits.exits, 0);
      await tester.pump(const Duration(milliseconds: 1));
      await tester.pump();
      expect(exits.exits, 1);
    },
  );

  testWidgets('a window close waits for ShutdownComplete before it exits', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    final _ExitRecorder exits = _mockExit(tester);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'shutdown'), hasLength(1));

    bridge.emit(const ProjectionEvent(seq: 2, engineStopped: true));
    await tester.pumpAndSettle();

    expect(await response, AppExitResponse.exit);
    expect(
      exits.exits,
      0,
      reason: 'returning exit lets the embedder quit; no extra quit call',
    );
  });

  testWidgets('a close gives up after three seconds without ShutdownComplete', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));
    _mockExit(tester);

    final Future<AppExitResponse> response = tester.binding
        .handleRequestAppExit();
    await tester.pump();
    await tester.pump(const Duration(seconds: 3));

    expect(await response, AppExitResponse.exit);
  });

  testWidgets('an engine stream that ends shows the retry surface', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await bridge.endEvents();
    await tester.pumpAndSettle();

    expect(
      containerOf(tester).read(projectionProvider).status,
      ProjectionStatus.failed,
    );
    expect(
      find.text('Lost the connection to the player engine'),
      findsOneWidget,
    );

    await tester.tap(find.text('Try again'));
    // The re-subscribe cancels the finished subscription first; give the event loop its turns
    // (`pumpAndSettle` stops as soon as no frame is scheduled).
    // Cancelling the finished stream subscription completes on the real event loop; the fake
    // async clock inside `testWidgets` does not schedule that turn by itself.
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pumpAndSettle();
    expect(
      containerOf(tester).read(projectionProvider).status,
      ProjectionStatus.ready,
      reason: 'the retry left the failed state',
    );

    expect(bridge.eventsCalls, 2, reason: 'retry re-subscribes');
    expect(find.byType(LibraryPage), findsOneWidget);
    expect(
      containerOf(tester).read(projectionProvider).status,
      ProjectionStatus.ready,
    );
  });

  testWidgets('a clean shutdown is not an error when the stream then ends', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    _mockExit(tester);

    bridge.emit(const ProjectionEvent(seq: 2, engineStopped: true));
    await tester.pumpAndSettle();
    await tester.pump(const Duration(milliseconds: 100));
    await tester.pumpAndSettle();
    await bridge.endEvents();
    await tester.pumpAndSettle();

    expect(
      containerOf(tester).read(projectionProvider).status,
      ProjectionStatus.ready,
    );
    expect(find.text('Lost the connection to the player engine'), findsNothing);
  });
}
