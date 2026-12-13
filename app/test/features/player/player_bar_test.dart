/// The player bar's seek slider: a position tick must never move a thumb the user is dragging.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

void main() {
  testWidgets('a position past the duration is clamped to the slider end', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    bridge.emit(const ProjectionEvent(seq: 2, positionS: 300));
    await tester.pump();
    await tester.pump();

    expect(tester.widget<Slider>(slider).value, 240);
  });

  testWidgets('a drag is clamped and dropped when the duration changes', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    tester.widget<Slider>(slider).onChanged!(999);
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 240);

    // A shorter track: the old drag value would point past the new end if it survived.
    bridge.emit(const ProjectionEvent(seq: 2, durationS: 120));
    await tester.pump();
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 0);
  });

  testWidgets('a new track drops the drag value', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    tester.widget<Slider>(slider).onChanged!(120);
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 120);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        currentChanged: true,
        current: Track(
          key: '/music/two.flac',
          title: 'Two',
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
        ),
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 0);
  });

  testWidgets('the seek bar keeps focus across a track change', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);
    // Stand in for a user who tabbed to the slider: focus the node it exposes.
    final Finder sliderFocus = find.descendant(
      of: slider,
      matching: find.byType(FocusableActionDetector),
    );
    final FocusNode focus = tester
        .widget<FocusableActionDetector>(sliderFocus)
        .focusNode!;
    focus.requestFocus();
    await tester.pump();
    expect(FocusManager.instance.primaryFocus, same(focus));

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        currentChanged: true,
        current: Track(
          key: '/music/two.flac',
          title: 'Two',
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(
      FocusManager.instance.primaryFocus,
      same(focus),
      reason: 'the same slider keeps the keyboard focus after a track change',
    );
    expect(focus.hasFocus, isTrue);
  });

  testWidgets('a zero duration disables the slider and clamps its labels', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 0),
    );
    final Slider slider = tester.widget<Slider>(find.byType(Slider));

    expect(slider.value, 0);
    expect(slider.max, 1);
    expect(slider.onChanged, isNull);
    expect(slider.onChangeStart, isNull);
    expect(slider.onChangeEnd, isNull);
  });

  testWidgets('a release past the end seeks to the duration, never beyond', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    tester.widget<Slider>(slider).onChangeEnd!(999);
    await tester.pump();

    final List<BridgeCall> seeks = bridge.calls
        .where((BridgeCall call) => call.name == 'seek')
        .toList(growable: false);
    expect(seeks, hasLength(1));
    expect(seeks.single.argument, 240);
  });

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
