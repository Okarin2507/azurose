/// WP5.7 review round 1 regressions: the Lifetime segment, period-switch
/// pending/error honesty, KPI overflow at small width with 200% text, story
/// keyboard scope and tap zones, Open-stats period handoff, plural forms, and
/// all-time per-source counts on the History tab.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_dialogs.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart'
    show
        Card,
        FilledButton,
        InkWell,
        LinearProgressIndicator,
        SingleChildScrollView,
        TabBar,
        TextButton,
        TextField;

import '../../support/fake_bridge.dart';
import '../../support/golden_harness.dart';
import '../../support/pump_app.dart';
import 'stats_fixtures.dart';

/// Pumps the app, opens Stats, and answers the pending compute with [summary].
Future<FakeBridge> _openStats(
  WidgetTester tester,
  RecapSummary summary, {
  Size size = const Size(1920, 1080),
}) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: size,
    snapshot: goldenLibrarySnapshot(),
  );
  bridge.listensTotalValue = 340;
  containerOf(tester).read(routerProvider).go(StatsRoutes.stats);
  for (int i = 0; i < 50; i++) {
    await tester.pump(const Duration(milliseconds: 10));
    if (bridge.calls.any((BridgeCall c) => c.name == 'computeRecap')) {
      break;
    }
  }
  bridge.answerLastRecap(summary);
  await tester.pumpAndSettle();
  return bridge;
}

Future<void> _pumpUntil(WidgetTester tester, bool Function() condition) async {
  for (int i = 0; i < 60; i++) {
    await tester.pump(const Duration(milliseconds: 10));
    if (condition()) {
      return;
    }
  }
}

int _computeCount(FakeBridge bridge) =>
    bridge.calls.where((BridgeCall c) => c.name == 'computeRecap').length;

Future<FakeBridge> _openDueStory(WidgetTester tester, RecapPeriod due) async {
  final FakeBridge bridge = await _openStats(tester, fixtureSummary());
  bridge.emitRecapDue(due);
  await tester.pumpAndSettle();
  bridge.answerLastRecap(fixtureSummary(period: due));
  await tester.pumpAndSettle();
  await tester.tap(find.widgetWithText(FilledButton, 'Open recap').first);
  await _pumpUntil(tester, () => _computeCount(bridge) >= 3);
  bridge.answerLastRecap(fixtureSummary(period: due));
  await tester.pumpAndSettle();
  return bridge;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('the Lifetime segment selects the lifetime period', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    await tester.tap(find.text('Lifetime'));
    await _pumpUntil(tester, () => _computeCount(bridge) >= 2);
    bridge.answerLastRecap(
      fixtureSummary(period: const RecapPeriod.lifetime()),
    );
    await tester.pumpAndSettle();
    expect(
      containerOf(tester).read(statsControllerProvider).period,
      const RecapPeriod.lifetime(),
    );
  });

  testWidgets('switching period shows progress while the new period computes', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    containerOf(tester)
        .read(statsControllerProvider.notifier)
        .setPeriod(const RecapPeriod.month(2026, 2));
    await tester.pump();
    await tester.pump();
    expect(find.byType(LinearProgressIndicator), findsWidgets);
    bridge.answerLastRecap(
      fixtureSummary(period: const RecapPeriod.month(2026, 2)),
    );
    await tester.pumpAndSettle();
    expect(find.text('February 2026'), findsOneWidget);
  });

  testWidgets('a failed period switch shows the error, not the stale summary', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    bridge.failStats = true;
    containerOf(tester)
        .read(statsControllerProvider.notifier)
        .setPeriod(const RecapPeriod.month(2026, 2));
    await tester.pumpAndSettle();
    expect(find.text("Can't read your history"), findsOneWidget);
  });

  testWidgets('KPI tiles do not overflow at 360 dp with 200% text', (
    WidgetTester tester,
  ) async {
    tester.platformDispatcher.textScaleFactorTestValue = 2.0;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await _openStats(tester, fixtureSummary(), size: const Size(360, 740));
    expect(find.text('Listening time'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('advance keys are ignored while the story is loading', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    const RecapPeriod due = RecapPeriod.month(2026, 2);
    bridge.emitRecapDue(due);
    await tester.pumpAndSettle();
    bridge.answerLastRecap(fixtureSummary(period: due));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Open recap').first);
    await _pumpUntil(tester, () => _computeCount(bridge) >= 3);
    // Still loading (story summary not answered yet): keys must not finish it.
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(bridge.markedRecapSeen, isEmpty);
    bridge.answerLastRecap(fixtureSummary(period: due));
    await tester.pumpAndSettle();
    expect(find.textContaining('FEBRUARY 2026 RECAP'), findsOneWidget);
    expect(bridge.markedRecapSeen, isEmpty);
  });

  testWidgets('tapping the slide advances, tapping left goes back', (
    WidgetTester tester,
  ) async {
    await _openDueStory(tester, const RecapPeriod.month(2026, 2));
    expect(find.textContaining('FEBRUARY 2026 RECAP'), findsOneWidget);
    await tester.tapAt(const Offset(1200, 400));
    await tester.pumpAndSettle();
    expect(find.text('MINUTES LISTENED'), findsOneWidget);
    await tester.tapAt(const Offset(300, 400));
    await tester.pumpAndSettle();
    expect(find.textContaining('FEBRUARY 2026 RECAP'), findsOneWidget);
  });

  testWidgets('Enter on the focused Previous button goes back, not forward', (
    WidgetTester tester,
  ) async {
    await _openDueStory(tester, const RecapPeriod.month(2026, 2));
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    expect(find.text('MINUTES LISTENED'), findsOneWidget);
    final TextButton previous = tester.widget(
      find.widgetWithText(TextButton, 'Previous slide'),
    );
    previous.focusNode?.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(find.textContaining('FEBRUARY 2026 RECAP'), findsOneWidget);
  });

  testWidgets('Open stats hands the recap period to the Stats page', (
    WidgetTester tester,
  ) async {
    await _openDueStory(tester, const RecapPeriod.month(2026, 2));
    for (int i = 0; i < 12; i++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
      await tester.pump();
      if (find.text('Done').evaluate().isNotEmpty) {
        break;
      }
    }
    await tester.tap(find.text('Open stats'));
    // Open stats sets the Stats period, whose compute must be answered before
    // the page settles (its mismatch progress line never settles).
    await _pumpUntil(
      tester,
      () =>
          containerOf(tester).read(statsControllerProvider).period ==
          const RecapPeriod.month(2026, 2),
    );
    await tester.pump();
    expect(
      containerOf(tester).read(statsControllerProvider).period,
      const RecapPeriod.month(2026, 2),
    );
  });

  testWidgets('singular counts use plural forms in the story', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: goldenLibrarySnapshot(),
    );
    bridge.listensTotalValue = 1;
    containerOf(tester)
        .read(routerProvider)
        .go(StatsRoutes.recapFor(const RecapPeriod.year(2026)));
    await _pumpUntil(tester, () => _computeCount(bridge) >= 1);
    bridge.answerLastRecap(fixtureSingularSummary());
    await tester.pumpAndSettle();
    expect(find.textContaining('1 play across 1 artist'), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    expect(find.textContaining('1 different track'), findsOneWidget);
  });

  testWidgets(
    'per-source removal names the all-time count, incl. off-period sources',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _openStats(tester, fixtureSummary());
      await tester.tap(find.text('History'));
      await tester.pumpAndSettle();
      await _pumpUntil(tester, () => _computeCount(bridge) >= 2);
      bridge.answerLastRecap(fixtureLifetimeSummary());
      await tester.pumpAndSettle();
      expect(find.textContaining('Last.fm'), findsWidgets);
      await tester.scrollUntilVisible(
        find.text('Remove').first,
        200,
        scrollable: find.byType(Scrollable).first,
      );
      await tester.tap(find.text('Remove').first);
      await tester.pumpAndSettle();
      // Spotify: 40 in the period, 400 all-time — the dialog must say 400.
      expect(find.textContaining('400'), findsWidgets);
      expect(find.textContaining('all 40 listens'), findsNothing);
    },
  );

  testWidgets('the activity slide label names its grain unit', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: goldenLibrarySnapshot(),
    );
    bridge.listensTotalValue = 340;
    containerOf(tester)
        .read(routerProvider)
        .go(StatsRoutes.recapFor(const RecapPeriod.last6Months()));
    await _pumpUntil(tester, () => _computeCount(bridge) >= 1);
    bridge.answerLastRecap(
      fixtureSummary(period: const RecapPeriod.last6Months()),
    );
    await tester.pumpAndSettle();
    // intro, minutes, first, artist, tracks, albums, then activity.
    for (int i = 0; i < 6; i++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
      await tester.pump();
    }
    await tester.pumpAndSettle();
    expect(
      find.bySemanticsLabel(RegExp(r'listening time per month')),
      findsWidgets,
    );
  });

  testWidgets(
    'recap story scrolls on a small viewport, taps advance, and zones do not take focus',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(800, 600),
        snapshot: goldenLibrarySnapshot(),
      );
      bridge.listensTotalValue = 340;
      containerOf(tester)
          .read(routerProvider)
          .go(StatsRoutes.recapFor(const RecapPeriod.month(2026, 2)));
      await _pumpUntil(tester, () => _computeCount(bridge) >= 1);
      bridge.answerLastRecap(
        fixtureSummary(period: const RecapPeriod.month(2026, 2)),
      );
      await tester.pumpAndSettle();

      // Shrink viewport height so the Top tracks slide overflows vertically.
      tester.view.physicalSize = const Size(800, 320);
      addTearDown(tester.view.resetPhysicalSize);
      await tester.pumpAndSettle();

      // Tap zones must not steal Tab focus.
      final List<InkWell> zones = tester
          .widgetList<InkWell>(find.byType(InkWell))
          .where((InkWell w) => w.child is SizedBox)
          .toList();
      expect(zones, hasLength(2));
      for (final InkWell zone in zones) {
        expect(zone.canRequestFocus, isFalse);
      }

      // Advance to the Top tracks slide (intro -> minutes -> first -> artist -> tracks),
      // which overflows a 320 dp viewport and requires scrolling.
      for (int i = 0; i < 4; i++) {
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
        await tester.pumpAndSettle();
      }
      final Finder scrollFinder = find.byType(SingleChildScrollView);
      expect(scrollFinder, findsOneWidget);
      final ScrollableState scrollable = tester.state<ScrollableState>(
        find.descendant(
          of: scrollFinder,
          matching: find.byType(Scrollable),
        ),
      );
      expect(scrollable.position.maxScrollExtent, greaterThan(0));
      expect(scrollable.position.pixels, 0);

      // Dragging vertically must scroll the slide rather than being eaten by tap zones.
      await tester.drag(scrollFinder, const Offset(0, -120));
      await tester.pumpAndSettle();
      expect(scrollable.position.pixels, greaterThan(0));

      // Tapping the right two-thirds still advances to the next slide (albums).
      await tester.tapAt(const Offset(600, 160));
      await tester.pumpAndSettle();
      expect(find.textContaining('TOP ALBUMS'), findsOneWidget);
    },
  );

  testWidgets(
    'History tab does not show period counts while lifetimeSources is null',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _openStats(tester, fixtureSummary());
      await tester.tap(find.text('History'));
      await tester.pumpAndSettle();
      // Lifetime compute has not been answered yet: period count (40) must NOT appear.
      expect(find.text('Recent listens'), findsOneWidget);
      expect(find.text('Remove'), findsNothing);
      expect(find.textContaining('40 listens'), findsNothing);

      // Once Lifetime finishes, the all-time count (400) appears.
      await _pumpUntil(tester, () => _computeCount(bridge) >= 2);
      bridge.answerLastRecap(fixtureLifetimeSummary());
      await tester.pumpAndSettle();
      expect(find.text('Remove'), findsWidgets);
      expect(find.textContaining('400'), findsWidgets);
    },
  );

  testWidgets(
    'showStatsClearSourceDialog without a count shows the all-history message',
    (WidgetTester tester) async {
      await _openStats(tester, fixtureSummary());
      final BuildContext context = tester.element(find.text('Overview'));
      final Future<bool> result = showStatsClearSourceDialog(
        context,
        sourceLabel: 'Spotify',
      );
      await tester.pumpAndSettle();
      expect(
        find.textContaining('all listens imported from Spotify across your whole history'),
        findsOneWidget,
      );
      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();
      expect(await result, isFalse);
    },
  );

  testWidgets(
    'StatsLayout initializes TabController from the persisted controller tab',
    (WidgetTester tester) async {
      await _openStats(tester, fixtureSummary());
      await tester.tap(
        find.descendant(
          of: find.byType(TabBar),
          matching: find.text('Artists'),
        ),
      );
      await tester.pumpAndSettle();
      expect(
        containerOf(tester).read(statsControllerProvider).tab,
        StatsTab.artists,
      );
      // Navigate away so StatsLayout unmounts, then return.
      containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
      await tester.pumpAndSettle();
      containerOf(tester).read(routerProvider).go(StatsRoutes.stats);
      await tester.pumpAndSettle();
      final TabBar tabBar = tester.widget<TabBar>(find.byType(TabBar));
      expect(tabBar.controller?.index, StatsTab.artists.index);
    },
  );

  testWidgets(
    'KPI cards in the same row share equal height when only one has a subtitle',
    (WidgetTester tester) async {
      await _openStats(tester, fixtureSummary());
      final Finder listenTimeCard = find.ancestor(
        of: find.text('Listening time'),
        matching: find.byType(Card),
      );
      final Finder playsCard = find.ancestor(
        of: find.text('Plays'),
        matching: find.byType(Card),
      );
      expect(
        tester.getSize(listenTimeCard).height,
        tester.getSize(playsCard).height,
      );
    },
  );

  testWidgets(
    'showStatsImportDialog disposes its TextEditingController after closing',
    (WidgetTester tester) async {
      await _openStats(tester, fixtureSummary());
      final BuildContext context = tester.element(find.text('Overview'));
      final Future<String?> result = showStatsImportDialog(context);
      await tester.pumpAndSettle();
      final TextField field = tester.widget<TextField>(
        find.byKey(const ValueKey<String>('statsHistoryPath')),
      );
      final TextEditingController controller = field.controller!;
      await tester.tap(find.text('Cancel'));
      await tester.pumpAndSettle();
      expect(await result, isNull);
      expect(
        () => controller.addListener(() {}),
        throwsA(isA<FlutterError>()),
      );
    },
  );
}
