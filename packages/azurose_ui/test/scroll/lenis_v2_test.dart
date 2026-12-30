/// WP-LENIS-2: continuous `ScrollActivity` glides, controller-less scroll
/// resolution, and trackpad 1:1 + kinetic coasting.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'scroll_test_helpers.dart';

Widget _host(
  Widget child, {
  TargetPlatform platform = TargetPlatform.linux,
  ScrollBehavior behavior = const AzuroseScrollBehavior(),
}) => MaterialApp(
  theme: ThemeData(platform: platform),
  scrollBehavior: behavior,
  home: Scaffold(
    body: Center(child: SizedBox(width: 400, height: 300, child: child)),
  ),
);

/// Mirrors AzuroseScrollBehavior's Lenis wrapper without RawScrollbar, so the
/// shared-controller test does not trip Flutter's single-position scrollbar
/// assertion that is unrelated to Lenis resolution.
class _LenisOnlyBehavior extends MaterialScrollBehavior {
  const _LenisOnlyBehavior();

  @override
  Widget buildScrollbar(
    BuildContext context,
    Widget child,
    ScrollableDetails details,
  ) {
    final bool vertical =
        details.direction == AxisDirection.down ||
        details.direction == AxisDirection.up;
    return vertical
        ? LenisSmoothScroll(
            controller: details.controller,
            axisDirection: details.direction,
            child: child,
          )
        : child;
  }
}

Widget _list(ScrollController? controller, {Key? key, bool primary = false}) =>
    ListView.builder(
      key: key,
      controller: controller,
      primary: primary ? true : null,
      itemExtent: 40,
      itemCount: 100,
      itemBuilder: (BuildContext context, int index) =>
          Center(child: Text('item $index')),
    );

Future<void> _scroll(
  WidgetTester tester,
  Offset position,
  Offset delta, {
  PointerDeviceKind kind = PointerDeviceKind.mouse,
  Duration timeStamp = Duration.zero,
}) async {
  await tester.sendEventToBinding(
    PointerScrollEvent(
      position: position,
      scrollDelta: delta,
      kind: kind,
      timeStamp: timeStamp,
    ),
  );
}

ScrollPosition _positionOf(WidgetTester tester, Finder list) => tester
    .state<ScrollableState>(
      find.descendant(of: list, matching: find.byType(Scrollable)),
    )
    .position;

void main() {
  group('continuous ScrollActivity', () {
    testWidgets('one glide emits exactly one ScrollStart/ScrollEnd pair', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      final List<ScrollNotification> log = <ScrollNotification>[];
      await tester.pumpWidget(
        _host(
          NotificationListener<ScrollNotification>(
            onNotification: (ScrollNotification notification) {
              if (notification.depth == 0) {
                log.add(notification);
              }
              return false;
            },
            child: _list(controller),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(tester.binding.transientCallbackCount, 0);

      final Offset center = tester.getCenter(find.byType(ListView));
      await _scroll(tester, center, const Offset(0, 40));
      await _scroll(tester, center, const Offset(0, 40));
      await _scroll(tester, center, const Offset(0, 40));
      expect(controller.offset, 0);
      expect(controller.position.isScrollingNotifier.value, isTrue);

      await pumpUntil(tester, () => controller.offset == 300, frames: 240);
      expect(controller.offset, 300);
      expect(controller.position.isScrollingNotifier.value, isFalse);

      int starts = 0;
      int ends = 0;
      int updates = 0;
      for (final ScrollNotification notification in log) {
        if (notification is ScrollStartNotification) {
          starts++;
        } else if (notification is ScrollEndNotification) {
          ends++;
        } else if (notification is ScrollUpdateNotification) {
          updates++;
        }
      }
      expect(starts, 1, reason: 'retargeting must not restart the glide');
      expect(ends, 1);
      expect(updates, greaterThan(1), reason: 'frames move via setPixels');
      await tester.pump(const Duration(milliseconds: 130));
      expect(tester.binding.transientCallbackCount, 0);
    });
  });

  group('position resolution', () {
    testWidgets('ListView without an explicit controller gets Lenis', (
      WidgetTester tester,
    ) async {
      await tester.pumpWidget(_host(_list(null)));
      await tester.pumpAndSettle();
      final Finder list = find.byType(ListView);
      final ScrollPosition position = _positionOf(tester, list);
      expect(position.pixels, 0);

      await _scroll(tester, tester.getCenter(list), const Offset(0, 40));
      expect(position.pixels, 0, reason: 'Lenis claims the wheel before jump');
      await tester.pump();
      expect(position.pixels, greaterThan(0));
      expect(position.pixels, lessThan(100));
      await pumpUntil(tester, () => position.pixels == 100, frames: 240);
      expect(position.pixels, 100);
      await tester.pump(const Duration(milliseconds: 130));
    });

    testWidgets('two ListViews sharing a PrimaryScrollController both glide', (
      WidgetTester tester,
    ) async {
      final ScrollController shared = ScrollController();
      addTearDown(shared.dispose);
      const Key firstKey = Key('first-list');
      const Key secondKey = Key('second-list');
      await tester.pumpWidget(
        _host(
          PrimaryScrollController(
            controller: shared,
            automaticallyInheritForPlatforms: <TargetPlatform>{
              TargetPlatform.linux,
            },
            child: Column(
              children: <Widget>[
                Expanded(child: _list(null, key: firstKey, primary: true)),
                const SizedBox(height: 8),
                Expanded(child: _list(null, key: secondKey, primary: true)),
              ],
            ),
          ),
          behavior: const _LenisOnlyBehavior(),
        ),
      );
      await tester.pumpAndSettle();
      expect(shared.positions.length, 2);

      final Finder first = find.byKey(firstKey);
      final Finder second = find.byKey(secondKey);
      final ScrollPosition firstPosition = _positionOf(tester, first);
      final ScrollPosition secondPosition = _positionOf(tester, second);

      await _scroll(tester, tester.getCenter(first), const Offset(0, 40));
      await pumpUntil(tester, () => firstPosition.pixels == 100, frames: 240);
      expect(firstPosition.pixels, 100);
      expect(secondPosition.pixels, 0);

      await _scroll(tester, tester.getCenter(second), const Offset(0, 40));
      await pumpUntil(tester, () => secondPosition.pixels == 100, frames: 240);
      expect(secondPosition.pixels, 100);
      expect(firstPosition.pixels, 100);
      await tester.pump(const Duration(milliseconds: 130));
    });
  });

  group('trackpad', () {
    testWidgets('applies deltas 1:1 and launches a kinetic coast on lift', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));
      final ScrollPosition position = controller.position;

      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 10),
      );
      expect(controller.offset, 30, reason: 'no 2.5x mouse-wheel scaling');
      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 26),
      );
      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 42),
      );
      expect(controller.offset, 90);
      expect(position.isScrollingNotifier.value, isTrue);

      // Wayland lift stop event (zero delta both axes).
      await _scroll(
        tester,
        center,
        Offset.zero,
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 58),
      );
      await tester.pump();
      final double afterLift = controller.offset;
      expect(afterLift, greaterThan(90));

      await pumpUntil(tester, () => !position.isScrollingNotifier.value, frames: 240);
      expect(position.isScrollingNotifier.value, isFalse);
      expect(controller.offset, greaterThan(300));
      final double settled = controller.offset;
      await tester.pump(const Duration(milliseconds: 200));
      expect(controller.offset, settled);
      await tester.pumpAndSettle();
      expect(controller.offset, settled);
      expect(tester.binding.transientCallbackCount, 0);
    });

    testWidgets('55 ms lift timer launches a coast without a stop event', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));
      final ScrollPosition position = controller.position;

      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 0),
      );
      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 16),
      );
      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 32),
      );
      expect(controller.offset, 90);

      await tester.pump(const Duration(milliseconds: 56));
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, greaterThan(90));
      await pumpUntil(tester, () => !position.isScrollingNotifier.value, frames: 240);
      expect(controller.offset, greaterThan(300));
      await tester.pump(const Duration(milliseconds: 200));
      await tester.pumpAndSettle();
      expect(tester.binding.transientCallbackCount, 0);
    });

    testWidgets('resting before a lift does not fling', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));
      final ScrollPosition position = controller.position;

      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 0),
      );
      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 16),
      );
      await _scroll(
        tester,
        center,
        const Offset(0, 30),
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 32),
      );
      await _scroll(
        tester,
        center,
        Offset.zero,
        kind: PointerDeviceKind.trackpad,
        timeStamp: const Duration(milliseconds: 100),
      );
      expect(controller.offset, 90);
      expect(position.isScrollingNotifier.value, isFalse);
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, 90);
      await tester.pump(const Duration(milliseconds: 200));
      await tester.pumpAndSettle();
      expect(controller.offset, 90);
      expect(tester.binding.transientCallbackCount, 0);
    });

    testWidgets('inertia cancel stops a wheel glide', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));
      final BuildContext itemContext = tester.element(find.text('item 3'));

      await _scroll(tester, center, const Offset(0, 40));
      await tester.pump(const Duration(milliseconds: 16));
      final double moved = controller.offset;
      expect(moved, greaterThan(0));
      expect(moved, lessThan(100));

      await tester.sendEventToBinding(
        PointerScrollInertiaCancelEvent(
          position: center,
          kind: PointerDeviceKind.mouse,
        ),
      );
      expect(ScrollGlideScope.isScrollingOf(itemContext), isFalse);
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, moved);
      await tester.pump(const Duration(milliseconds: 200));
      await tester.pumpAndSettle();
      expect(controller.offset, moved);
      expect(tester.binding.transientCallbackCount, 0);
    });

    testWidgets('PointerPanZoomStart cancels a wheel glide', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));

      await _scroll(tester, center, const Offset(0, 40));
      await tester.pump(const Duration(milliseconds: 16));
      final double moved = controller.offset;
      expect(moved, greaterThan(0));
      expect(moved, lessThan(100));

      await tester.sendEventToBinding(
        PointerPanZoomStartEvent(position: center, pointer: 7, device: 1),
      );
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, moved);
      await tester.pump(const Duration(milliseconds: 200));
      await tester.pumpAndSettle();
      expect(controller.offset, moved);
      expect(tester.binding.transientCallbackCount, 0);
    });

    test('lenisReleaseVelocity handles empty, stale, clamp, and negative', () {
      expect(
        lenisReleaseVelocity(const <LenisTouchSample>[], Duration.zero),
        0,
      );
      expect(
        lenisReleaseVelocity(<LenisTouchSample>[
          const LenisTouchSample(at: Duration(milliseconds: 10), dy: 30),
        ], const Duration(milliseconds: 90)),
        0,
        reason: 'rest exceeding 50 ms does not fling',
      );
      expect(
        lenisReleaseVelocity(
          <LenisTouchSample>[
            const LenisTouchSample(at: Duration(milliseconds: 10), dy: 300),
            const LenisTouchSample(at: Duration(milliseconds: 20), dy: 300),
          ],
          const Duration(milliseconds: 25),
          requireRecent: false,
        ),
        lenisFlingMaxSpeed,
      );
      expect(
        lenisReleaseVelocity(<LenisTouchSample>[
          const LenisTouchSample(at: Duration(milliseconds: 10), dy: -30),
          const LenisTouchSample(at: Duration(milliseconds: 26), dy: -30),
        ], const Duration(milliseconds: 30)),
        lessThan(-lenisFlingMinSpeed),
      );
    });

    testWidgets(
      'vertical ListView inside horizontal PageView resolves its own vertical position',
      (WidgetTester tester) async {
        final ScrollController inner = ScrollController();
        addTearDown(inner.dispose);
        await tester.pumpWidget(
          _host(PageView(children: <Widget>[_list(inner), const SizedBox()])),
        );
        await tester.pumpAndSettle();
        await _scroll(
          tester,
          tester.getCenter(find.byType(ListView)),
          const Offset(0, 40),
        );
        await tester.pump(const Duration(milliseconds: 16));
        expect(inner.offset, greaterThan(0));
        expect(inner.offset, lessThan(100));
        await pumpUntil(tester, () => (inner.offset - 100).abs() < 0.01, frames: 240);
        expect(inner.offset, closeTo(100, 0.01));
        await tester.pumpAndSettle();
        expect(tester.binding.transientCallbackCount, 0);
      },
    );

    testWidgets(
      'disableAnimations flipping true mid-trackpad-swipe prevents kinetic fling',
      (WidgetTester tester) async {
        final ScrollController controller = ScrollController();
        final ValueNotifier<bool> disable = ValueNotifier<bool>(false);
        addTearDown(controller.dispose);
        addTearDown(disable.dispose);
        await tester.pumpWidget(
          ValueListenableBuilder<bool>(
            valueListenable: disable,
            builder: (BuildContext context, bool disabled, Widget? _) =>
                MaterialApp(
                  theme: ThemeData(platform: TargetPlatform.linux),
                  scrollBehavior: const AzuroseScrollBehavior(),
                  builder: (BuildContext context, Widget? child) => MediaQuery(
                    data: MediaQuery.of(
                      context,
                    ).copyWith(disableAnimations: disabled),
                    child: child!,
                  ),
                  home: Scaffold(
                    body: Center(
                      child: SizedBox(
                        width: 400,
                        height: 300,
                        child: _list(controller),
                      ),
                    ),
                  ),
                ),
          ),
        );
        await tester.pumpAndSettle();
        final Offset center = tester.getCenter(find.byType(ListView));

        await _scroll(
          tester,
          center,
          const Offset(0, 30),
          kind: PointerDeviceKind.trackpad,
          timeStamp: const Duration(milliseconds: 0),
        );
        await _scroll(
          tester,
          center,
          const Offset(0, 30),
          kind: PointerDeviceKind.trackpad,
          timeStamp: const Duration(milliseconds: 16),
        );
        expect(controller.offset, 60);

        disable.value = true;
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 60));
        await tester.pump(const Duration(milliseconds: 100));
        expect(controller.offset, 60);
        await tester.pumpAndSettle();
        expect(tester.binding.transientCallbackCount, 0);
      },
    );
  });

  group('LenisDesktopScrollPhysics & LenisBallisticSimulation', () {
    test('exponential coast matches v / FLING_LAMBDA and stops at stopSpeed', () {
      final LenisBallisticSimulation sim = LenisBallisticSimulation(
        position: 100.0,
        velocity: 1600.0,
        minExtent: 0.0,
        maxExtent: 5000.0,
      );
      expect(sim.x(0), 100.0);
      expect(sim.dx(0), 1600.0);
      expect(sim.isDone(0), isFalse);
      // Halfway through coast: monotonic progress, decaying velocity.
      expect(sim.x(0.25), greaterThan(350.0));
      expect(sim.dx(0.25), lessThan(800.0));
      // Full coast approaches 100 + 1600 / 3.2 = 600 px and finishes once speed < 24 px/s.
      expect(sim.x(2.0), closeTo(600.0, 2.0));
      expect(sim.isDone(2.0), isTrue);
    });

    test('clamps extreme velocity to lenisFlingMaxSpeed and clamps to extents', () {
      final LenisBallisticSimulation high = LenisBallisticSimulation(
        position: 0.0,
        velocity: 20000.0,
        minExtent: 0.0,
        maxExtent: 10000.0,
      );
      expect(high.dx(0), lenisFlingMaxSpeed);
      expect(high.x(3.0), closeTo(lenisFlingMaxSpeed / lenisFlingLambda, 5.0));

      final LenisBallisticSimulation bounded = LenisBallisticSimulation(
        position: 400.0,
        velocity: 3200.0,
        minExtent: 0.0,
        maxExtent: 500.0,
      );
      expect(bounded.x(1.0), 500.0);
      expect(bounded.dx(1.0), 0.0);
      expect(bounded.isDone(1.0), isTrue);
    });

    test('respects minFlingVelocity, boundaries, and disableAnimations', () {
      final FixedScrollMetrics metrics = FixedScrollMetrics(
        minScrollExtent: 0,
        maxScrollExtent: 2000,
        pixels: 500,
        viewportDimension: 300,
        axisDirection: AxisDirection.down,
        devicePixelRatio: 1.0,
      );
      const LenisDesktopScrollPhysics physics = LenisDesktopScrollPhysics();
      expect(physics.createBallisticSimulation(metrics, 80.0), isNull);
      expect(
        physics.createBallisticSimulation(metrics, 1200.0),
        isA<LenisBallisticSimulation>(),
      );

      const LenisDesktopScrollPhysics reduced = LenisDesktopScrollPhysics(
        disableAnimations: true,
      );
      expect(reduced.createBallisticSimulation(metrics, 1200.0), isNull);

      final ScrollMetrics atTop = metrics.copyWith(pixels: 0);
      expect(physics.createBallisticSimulation(atTop, -500.0), isNull);
    });

    testWidgets('AzuroseScrollBehavior applies LenisDesktopScrollPhysics on desktop only', (
      WidgetTester tester,
    ) async {
      late ScrollPhysics linuxPhysics;
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeData(platform: TargetPlatform.linux),
          scrollBehavior: const AzuroseScrollBehavior(),
          home: Builder(
            builder: (BuildContext context) {
              linuxPhysics = ScrollConfiguration.of(
                context,
              ).getScrollPhysics(context);
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(linuxPhysics, isA<LenisDesktopScrollPhysics>());

      late ScrollPhysics androidPhysics;
      await tester.pumpWidget(
        MaterialApp(
          key: const ValueKey<String>('android-behavior'),
          theme: ThemeData(platform: TargetPlatform.android),
          scrollBehavior: const AzuroseScrollBehavior(),
          home: Builder(
            builder: (BuildContext context) {
              androidPhysics = ScrollConfiguration.of(
                context,
              ).getScrollPhysics(context);
              return const SizedBox.shrink();
            },
          ),
        ),
      );
      expect(androidPhysics, isNot(isA<LenisDesktopScrollPhysics>()));
      expect(androidPhysics, isA<LenisTouchScrollPhysics>());

      final FixedScrollMetrics touchMetrics = FixedScrollMetrics(
        minScrollExtent: 0,
        maxScrollExtent: 2000,
        pixels: 400,
        viewportDimension: 600,
        axisDirection: AxisDirection.down,
        devicePixelRatio: 1.0,
      );
      const LenisTouchScrollPhysics touch = LenisTouchScrollPhysics();
      expect(touch.createBallisticSimulation(touchMetrics, 50.0), isNull);
      expect(
        touch.createBallisticSimulation(touchMetrics, 1400.0),
        isA<LenisBallisticSimulation>(),
      );
      const LenisTouchScrollPhysics touchReduced = LenisTouchScrollPhysics(
        disableAnimations: true,
      );
      expect(
        touchReduced.createBallisticSimulation(touchMetrics, 1400.0),
        isNull,
      );
    });

    testWidgets('Wayland PointerPanZoom trackpad flick coasts with Lenis physics', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();

      await tester.trackpadFling(
        find.byType(ListView),
        const Offset(0, -240),
        1600,
      );
      final double afterLift = controller.offset;
      expect(afterLift, greaterThan(0));
      await tester.pumpAndSettle();
      expect(controller.offset, greaterThan(afterLift + 100));
      expect(tester.binding.transientCallbackCount, 0);
    });
  });
}
