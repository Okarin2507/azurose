/// Lenis smooth scrolling, `ScrollGlideScope` and `AzuroseScrollBehavior`.
library;

import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

Widget _host(
  Widget child, {
  TargetPlatform platform = TargetPlatform.linux,
  bool disableAnimations = false,
}) => MaterialApp(
  theme: ThemeData(platform: platform),
  scrollBehavior: const AzuroseScrollBehavior(),
  builder: (BuildContext context, Widget? child) {
    if (!disableAnimations) {
      return child!;
    }
    return MediaQuery(
      data: MediaQuery.of(context).copyWith(disableAnimations: true),
      child: child!,
    );
  },
  home: Scaffold(
    body: Center(child: SizedBox(width: 400, height: 300, child: child)),
  ),
);

Widget _list(ScrollController controller, {Key? key}) => ListView.builder(
  key: key,
  controller: controller,
  itemExtent: 40,
  itemCount: 100,
  itemBuilder: (BuildContext context, int index) =>
      Center(child: Text('item $index')),
);

Future<void> _wheel(
  WidgetTester tester,
  Offset position,
  Offset delta, {
  PointerDeviceKind kind = PointerDeviceKind.mouse,
  void Function(bool allowPlatformDefault)? onRespond,
}) async {
  await tester.sendEventToBinding(
    PointerScrollEvent(
      position: position,
      scrollDelta: delta,
      kind: kind,
      onRespond: onRespond == null
          ? null
          : ({required bool allowPlatformDefault}) =>
                onRespond(allowPlatformDefault),
    ),
  );
}

Future<void> _pumpUntil(
  WidgetTester tester,
  bool Function() condition, {
  int frames = 120,
}) async {
  for (int i = 0; i < frames && !condition(); i++) {
    await tester.pump(const Duration(milliseconds: 16));
  }
}

void main() {
  group('lenisStep', () {
    test('is frame-rate independent at 60 Hz and 120 Hz', () {
      double at60 = 0;
      double at120 = 0;
      for (int i = 0; i < 30; i++) {
        at60 = lenisStep(at60, 1000, 1 / 60);
      }
      for (int i = 0; i < 60; i++) {
        at120 = lenisStep(at120, 1000, 1 / 120);
      }
      expect(at60, closeTo(at120, 1e-6));
      expect(at60, greaterThan(0));
      expect(at60, lessThan(1000));
    });

    test('settles within settlePx', () {
      expect(lenisStep(99.6, 100, 1 / 60), 100);
      expect(lenisStep(100.4, 100, 1 / 60), 100);
      expect(lenisStep(99.0, 100, 1 / 60), greaterThan(99.0));
      expect(lenisStep(99.0, 100, 1 / 60), lessThan(100.0));
    });

    test('clamps negative and excessive frame deltas', () {
      expect(lenisStep(0, 1000, -1), 0);
      expect(lenisStep(0, 1000, 1.0), lenisStep(0, 1000, lenisMaxDt));
      expect(lenisStep(0, 1000, 0), 0);
    });

    test('scales mouse-wheel notches smoothly without discontinuity', () {
      expect(lenisWheelDelta(0), 0);
      expect(lenisWheelDelta(20), 50);
      expect(lenisWheelDelta(40), 100);
      expect(lenisWheelDelta(-40), -100);
      expect(lenisWheelDelta(53), 100);
      expect(lenisWheelDelta(79.5), 100);
      expect(lenisWheelDelta(80), 100);
      expect(lenisWheelDelta(120), 150);
      expect(lenisWheelDelta(160), 200);
      expect(lenisWheelDelta(5000), 600);
      expect(lenisWheelDelta(-5000), -600);
    });
  });

  group('LenisSmoothScroll', () {
    testWidgets('intercepts the mouse wheel and glides smoothly to target', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      expect(controller.offset, 0);

      final BuildContext itemContext = tester.element(find.text('item 3'));
      expect(ScrollGlideScope.isScrollingOf(itemContext), isFalse);

      await _wheel(
        tester,
        tester.getCenter(find.byType(ListView)),
        const Offset(0, 40),
      );
      expect(
        controller.offset,
        0,
        reason: 'Lenis intercepts the wheel before the native jump',
      );
      expect(ScrollGlideScope.isScrollingOf(itemContext), isTrue);

      await tester.pump();
      final double first = controller.offset;
      expect(first, greaterThan(0));
      expect(first, lessThan(100));
      await tester.pump(const Duration(milliseconds: 16));
      final double second = controller.offset;
      expect(second, greaterThan(first));
      expect(second, lessThan(100));

      await _pumpUntil(tester, () => controller.offset == 100);
      expect(controller.offset, 100);
      expect(ScrollGlideScope.isScrollingOf(itemContext), isTrue);

      await tester.pump(const Duration(milliseconds: 130));
      expect(ScrollGlideScope.isScrollingOf(itemContext), isFalse);
      await tester.pumpAndSettle();
      expect(tester.binding.transientCallbackCount, 0);
      expect(controller.offset, 100);
    });

    testWidgets('rapid notches accumulate into one glide', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();

      final Offset center = tester.getCenter(find.byType(ListView));
      await _wheel(tester, center, const Offset(0, 40));
      await _wheel(tester, center, const Offset(0, 40));
      await _wheel(tester, center, const Offset(0, 40));
      expect(controller.offset, 0);

      await _pumpUntil(tester, () => controller.offset == 300);
      expect(controller.offset, 300);
      await tester.pump(const Duration(milliseconds: 130));
      expect(controller.offset, 300);
    });

    testWidgets('disableAnimations uses the native immediate jump', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        _host(_list(controller), disableAnimations: true),
      );
      await tester.pumpAndSettle();

      await _wheel(
        tester,
        tester.getCenter(find.byType(ListView)),
        const Offset(0, 40),
      );
      expect(controller.offset, 40);
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, 40);
      await tester.pumpAndSettle();
      expect(controller.offset, 40);
    });

    testWidgets('Shift and Ctrl wheels pass through to native scrolling', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));

      bool? shiftDefault;
      await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await _wheel(
        tester,
        center,
        const Offset(0, 40),
        onRespond: (bool allow) => shiftDefault = allow,
      );
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      expect(shiftDefault, isTrue, reason: 'Lenis does not claim Shift+wheel');
      expect(controller.offset, 0);

      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await _wheel(tester, center, const Offset(0, 40));
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      expect(controller.offset, 40);
    });

    testWidgets('trackpad pointer scroll moves 1:1 through an activity', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();

      await _wheel(
        tester,
        tester.getCenter(find.byType(ListView)),
        const Offset(0, 40),
        kind: PointerDeviceKind.trackpad,
      );
      expect(controller.offset, 40);
      expect(controller.position.isScrollingNotifier.value, isTrue);
      await tester.pump(const Duration(milliseconds: 60));
      expect(controller.offset, 40);
      expect(controller.position.isScrollingNotifier.value, isFalse);
      await tester.pump(const Duration(milliseconds: 100));
      await tester.pumpAndSettle();
      expect(tester.binding.transientCallbackCount, 0);
    });

    testWidgets('an inner scrollable that can scroll wins over the parent', (
      WidgetTester tester,
    ) async {
      final ScrollController outer = ScrollController();
      final ScrollController inner = ScrollController();
      addTearDown(outer.dispose);
      addTearDown(inner.dispose);
      const Key innerKey = Key('inner-list');
      await tester.pumpWidget(
        _host(
          ListView(
            controller: outer,
            children: <Widget>[
              const SizedBox(height: 100),
              SizedBox(
                height: 150,
                child: ListView.builder(
                  key: innerKey,
                  controller: inner,
                  itemExtent: 40,
                  itemCount: 20,
                  itemBuilder: (BuildContext context, int index) =>
                      Center(child: Text('inner $index')),
                ),
              ),
              const SizedBox(height: 700),
            ],
          ),
        ),
      );
      await tester.pumpAndSettle();

      await _wheel(
        tester,
        tester.getCenter(find.byKey(innerKey)),
        const Offset(0, 40),
      );
      expect(outer.offset, 0);
      await tester.pump();
      expect(inner.offset, greaterThan(0));
      await _pumpUntil(tester, () => inner.offset == 100);
      expect(inner.offset, 100);
      expect(outer.offset, 0);
      await tester.pump(const Duration(milliseconds: 130));
    });

    testWidgets('a boundary wheel bubbles to the parent scrollable', (
      WidgetTester tester,
    ) async {
      final ScrollController outer = ScrollController();
      final ScrollController inner = ScrollController();
      addTearDown(outer.dispose);
      addTearDown(inner.dispose);
      const Key innerKey = Key('inner-list');
      await tester.pumpWidget(
        _host(
          ListView(
            controller: outer,
            children: <Widget>[
              const SizedBox(height: 100),
              SizedBox(
                height: 150,
                child: ListView.builder(
                  key: innerKey,
                  controller: inner,
                  itemExtent: 40,
                  itemCount: 20,
                  itemBuilder: (BuildContext context, int index) =>
                      Center(child: Text('inner $index')),
                ),
              ),
              const SizedBox(height: 700),
            ],
          ),
        ),
      );
      await tester.pumpAndSettle();
      inner.jumpTo(inner.position.maxScrollExtent);
      await tester.pump();
      final double innerMax = inner.offset;
      expect(innerMax, greaterThan(0));

      await _wheel(
        tester,
        tester.getCenter(find.byKey(innerKey)),
        const Offset(0, 40),
      );
      expect(outer.offset, 0);
      await tester.pump();
      expect(outer.offset, greaterThan(0));
      await _pumpUntil(tester, () => outer.offset == 100);
      expect(outer.offset, 100);
      expect(inner.offset, innerMax);
      await tester.pump(const Duration(milliseconds: 130));
    });

    testWidgets('pointer down cancels the glide immediately', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));
      final BuildContext itemContext = tester.element(find.text('item 3'));

      await _wheel(tester, center, const Offset(0, 40));
      await tester.pump();
      final double moved = controller.offset;
      expect(moved, greaterThan(0));
      expect(moved, lessThan(100));

      final TestGesture gesture = await tester.startGesture(
        center,
        kind: PointerDeviceKind.mouse,
      );
      await gesture.up();
      expect(ScrollGlideScope.isScrollingOf(itemContext), isFalse);
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, moved);
      await tester.pump(const Duration(milliseconds: 200));
      expect(controller.offset, moved);
    });

    testWidgets('a programmatic jump cancels the glide', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));

      await _wheel(tester, center, const Offset(0, 40));
      await tester.pump();
      expect(controller.offset, greaterThan(0));
      expect(controller.offset, lessThan(100));

      controller.jumpTo(500);
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, 500);
      final BuildContext jumpedContext = tester.element(find.text('item 14'));
      expect(ScrollGlideScope.isScrollingOf(jumpedContext), isFalse);
      await tester.pump(const Duration(milliseconds: 200));
      expect(controller.offset, 500);
    });

    testWidgets('mobile touch drag tracks scrolling via ScrollGlideScope', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        _host(_list(controller), platform: TargetPlatform.android),
      );
      await tester.pumpAndSettle();
      final BuildContext itemContext = tester.element(find.text('item 3'));
      expect(ScrollGlideScope.isScrollingOf(itemContext), isFalse);

      final TestGesture gesture = await tester.startGesture(
        tester.getCenter(find.byType(ListView)),
      );
      await gesture.moveBy(const Offset(0, -80));
      await tester.pump();
      expect(ScrollGlideScope.isScrollingOf(itemContext), isTrue);

      await gesture.up();
      await tester.pumpAndSettle();
      expect(ScrollGlideScope.isScrollingOf(itemContext), isFalse);
    });

    testWidgets('ignores NeverScrollableScrollPhysics lists', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(
        _host(
          ListView.builder(
            controller: controller,
            physics: const NeverScrollableScrollPhysics(),
            itemExtent: 40,
            itemCount: 50,
            itemBuilder: (BuildContext context, int index) =>
                Center(child: Text('item $index')),
          ),
        ),
      );
      await tester.pumpAndSettle();
      await _wheel(
        tester,
        tester.getCenter(find.byType(ListView)),
        const Offset(0, 40),
      );
      await tester.pump(const Duration(milliseconds: 200));
      expect(controller.offset, 0);
    });

    testWidgets('same-frame external jump rebases subsequent wheel notch', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      final Offset center = tester.getCenter(find.byType(ListView));

      await _wheel(tester, center, const Offset(0, 40));
      await tester.pump();
      expect(controller.offset, lessThan(100));

      // Jump externally and send another notch before the next tick runs.
      controller.jumpTo(500);
      await _wheel(tester, center, const Offset(0, 40));
      await _pumpUntil(tester, () => (controller.offset - 600).abs() < 0.01);
      expect(controller.offset, closeTo(600, 0.01));
    });

    testWidgets('Meta + wheel passes through to native scrolling', (
      WidgetTester tester,
    ) async {
      final ScrollController controller = ScrollController();
      addTearDown(controller.dispose);
      await tester.pumpWidget(_host(_list(controller)));
      await tester.pumpAndSettle();
      await tester.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
      addTearDown(() => tester.sendKeyUpEvent(LogicalKeyboardKey.metaLeft));
      await _wheel(
        tester,
        tester.getCenter(find.byType(ListView)),
        const Offset(0, 40),
      );
      expect(controller.offset, 40);
      await tester.pump(const Duration(milliseconds: 16));
      expect(controller.offset, 40);
    });
  });
}
