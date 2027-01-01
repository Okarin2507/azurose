/// Interface scaling tests (`ui.appScale`, `ScaledAppViewport`, Appearance row):
/// verifies 80%–125% scaling, 5% normalization, safe narrow-viewport clamping,
/// persistence/reset, and overflow-free layout across desktop and mobile sizes.
library;

import 'dart:convert';

import 'package:azurose/app/router.dart';
import 'package:azurose/app/scaled_app_viewport.dart';
import 'package:azurose/core/state/app_scale.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

void main() {
  group('normalizeAppScale and viewport clamping', () {
    test('clamps to [0.80, 1.25] and snaps to 5% increments', () {
      expect(normalizeAppScale(0.50), 0.80);
      expect(normalizeAppScale(0.82), 0.80);
      expect(normalizeAppScale(0.83), 0.85);
      expect(normalizeAppScale(1.0), 1.0);
      expect(normalizeAppScale(1.13), 1.15);
      expect(normalizeAppScale(1.50), 1.25);
      expect(normalizeAppScale(double.nan), 1.0);
    });

    test(
      'clamps upscaling on narrow/short viewports so logical size stays safe',
      () {
        expect(
          effectiveAppScaleForViewport(
            requestedScale: 1.25,
            viewportSize: const Size(1280, 720),
          ),
          1.25,
        );
        // 360 / 320 = 1.125 caps 1.25 so compact phones never go below 320 dp.
        expect(
          effectiveAppScaleForViewport(
            requestedScale: 1.25,
            viewportSize: const Size(360, 800),
          ),
          closeTo(1.125, 0.0001),
        );
        // Downscaling is always allowed on compact phones.
        expect(
          effectiveAppScaleForViewport(
            requestedScale: 0.85,
            viewportSize: const Size(360, 800),
          ),
          0.85,
        );
        // Mini player window (400×122) never upscales vertically past 1.0.
        expect(
          effectiveAppScaleForViewport(
            requestedScale: 1.20,
            viewportSize: const Size(400, 122),
          ),
          1.0,
        );
      },
    );
  });

  testWidgets(
    'ScaledAppViewport scales logical MediaQuery size and resets at 1.0',
    (WidgetTester tester) async {
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(1000, 800);
      addTearDown(tester.view.reset);
      Size? seenSize;
      double? seenDpr;

      Widget probe(double scale) => MediaQuery(
        data: const MediaQueryData(
          size: Size(1000, 800),
          devicePixelRatio: 2.0,
        ),
        child: SizedBox(
          width: 1000,
          height: 800,
          child: ScaledAppViewport(
            scale: scale,
            child: Builder(
              builder: (BuildContext context) {
                seenSize = MediaQuery.sizeOf(context);
                seenDpr = MediaQuery.devicePixelRatioOf(context);
                return const SizedBox.expand();
              },
            ),
          ),
        ),
      );

      await tester.pumpWidget(probe(1.0));
      expect(find.byType(FittedBox), findsNothing);
      expect(seenSize, const Size(1000, 800));
      expect(seenDpr, 2.0);

      await tester.pumpWidget(probe(1.25));
      expect(find.byType(FittedBox), findsOneWidget);
      expect(seenSize, const Size(800, 640));
      expect(seenDpr, 2.5);

      await tester.pumpWidget(probe(0.80));
      expect(seenSize, const Size(1250, 1000));
      expect(seenDpr, closeTo(1.6, 0.0001));
    },
  );

  testWidgets(
    'ScaledAppViewport preserves child state across 1.0 transitions',
    (WidgetTester tester) async {
      int initCount = 0;

      Widget host(double scale) => MediaQuery(
        data: const MediaQueryData(size: Size(1000, 800), devicePixelRatio: 1),
        child: SizedBox(
          width: 1000,
          height: 800,
          child: ScaledAppViewport(
            scale: scale,
            child: _InitCounter(onInit: () => initCount++),
          ),
        ),
      );

      await tester.pumpWidget(host(1.0));
      expect(initCount, 1);

      await tester.pumpWidget(host(1.25));
      expect(
        initCount,
        1,
        reason: 'crossing 1.0 -> 1.25 must reparent without remounting',
      );

      await tester.pumpWidget(host(1.0));
      expect(
        initCount,
        1,
        reason: 'crossing 1.25 -> 1.0 must reparent without remounting',
      );
    },
  );

  testWidgets(
    'Appearance shows Material color source and Interface scale with Reset',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1280, 800),
        uiState: <String, String>{appScaleUiKey: jsonEncode(1.15)},
      );
      containerOf(tester).read(routerProvider).go('/settings/appearance');
      await tester.pumpAndSettle();

      expect(find.text('Material color source'), findsOneWidget);
      expect(find.text('Default'), findsOneWidget);
      expect(find.text('Cover'), findsOneWidget);
      expect(find.text('Wallpaper'), findsOneWidget);
      expect(find.text('Interface scale'), findsOneWidget);
      expect(find.text('115%'), findsOneWidget);
      expect(tester.takeException(), isNull);

      await tester.tap(find.text('Reset'));
      await tester.pumpAndSettle();

      expect(find.text('100%'), findsOneWidget);
      expect(bridge.uiStateStore.containsKey(appScaleUiKey), isFalse);
      expect(tester.takeException(), isNull);
    },
  );

  for (final String locale in <String>['en', 'vi']) {
    testWidgets(
      'compact mobile layout and Appearance stay overflow-free at 125% ($locale)',
      (WidgetTester tester) async {
        await pumpApp(
          tester,
          size: const Size(390, 844),
          uiState: <String, String>{
            appScaleUiKey: jsonEncode(1.25),
            'ui.locale': jsonEncode(locale),
          },
          snapshot: testSnapshot(
            current: testTrack,
            playing: true,
            durationS: 240,
          ),
        );
        expect(tester.takeException(), isNull);

        containerOf(tester).read(routerProvider).go('/settings/appearance');
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
      },
    );
  }
}

class _InitCounter extends StatefulWidget {
  const _InitCounter({required this.onInit});

  final VoidCallback onInit;

  @override
  State<_InitCounter> createState() => _InitCounterState();
}

class _InitCounterState extends State<_InitCounter> {
  @override
  void initState() {
    super.initState();
    widget.onInit();
  }

  @override
  Widget build(BuildContext context) => const SizedBox.expand();
}
