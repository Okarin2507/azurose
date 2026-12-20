/// WP-LENIS-2: continuous `ScrollActivity` glides, controller-less scroll
/// resolution, and trackpad 1:1 + kinetic coasting.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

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

Future<void> _pumpUntil(
  WidgetTester tester,
  bool Function() condition, {
  int frames = 240,
}) async {
  for (int i = 0; i < frames && !condition(); i++) {
    await tester.pump(const Duration(milliseconds: 16));
  }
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

      await _pumpUntil(tester, () => controller.offset == 300);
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
      await _pumpUntil(tester, () => position.pixels == 100);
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
      await _pumpUntil(tester, () => firstPosition.pixels == 100);
      expect(firstPosition.pixels, 100);
      expect(secondPosition.pixels, 0);

      await _scroll(tester, tester.getCenter(second), const Offset(0, 40));
      await _pumpUntil(tester, () => secondPosition.pixels == 100);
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

      await _pumpUntil(tester, () => !position.isScrollingNotifier.value);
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
      await _pumpUntil(tester, () => !position.isScrollingNotifier.value);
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
  });
}
