/// The player bar's seek slider: a position tick must never move a thumb the user is dragging.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

void main() {
  testWidgets('a position tick does not move the seek thumb during a drag', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);
    final Rect rect = tester.getRect(slider);

    final TestGesture gesture = await tester.startGesture(
      Offset(rect.left + 24, rect.center.dy),
    );
    await gesture.moveTo(Offset(rect.center.dx, rect.center.dy));
    await tester.pump();
    final double dragValue = tester.widget<Slider>(slider).value;
    expect(dragValue, greaterThan(0));

    bridge.emit(const ProjectionEvent(seq: 2, positionS: 200));
    await tester.pump();
    expect(
      tester.widget<Slider>(slider).value,
      dragValue,
      reason: 'the tick must not fight the pointer',
    );

    await gesture.up();
    await tester.pumpAndSettle();

    final List<BridgeCall> seeks = bridge.calls
        .where((BridgeCall call) => call.name == 'seek')
        .toList(growable: false);
    expect(seeks, hasLength(1), reason: 'release seeks once');

    // After the drag the notifier owns the thumb again.
    bridge.emit(const ProjectionEvent(seq: 3, positionS: 100));
    await tester.pump();
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, closeTo(100, 0.001));
  });
}
