/// The Stats page and recap story widgets (WP5.7): overview KPIs and charts, the §8
/// states (empty, history off, error, period-empty), the due card, the history tools
/// dialogs, and the story's tap/keyboard navigation with its seen rule.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_panel.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show FilledButton, TextField;

import '../../support/fake_bridge.dart';
import '../../support/golden_harness.dart';
import '../../support/pump_app.dart';
import 'stats_fixtures.dart';

/// Pumps the app, opens Stats, and answers the pending compute with [summary].
Future<FakeBridge> _openStats(
  WidgetTester tester,
  RecapSummary summary, {
  int listensTotal = 340,
  bool listeningStats = true,
  Size size = const Size(1920, 1080),
}) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: size,
    snapshot: goldenLibrarySnapshot(),
  );
  bridge.listensTotalValue = listensTotal;
  bridge.appSettings = AppSettings.defaults().copyWith(
    listeningStats: listeningStats,
  );
  containerOf(tester).read(routerProvider).go(StatsRoutes.stats);
  // Bounded pumps, not pumpAndSettle: while the compute is pending the page shows
  // the thin progress line after 300 ms, which never settles.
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

/// Pumps until [condition] holds or the budget runs out (never pumpAndSettle while
/// a progress line is legitimately animating).
Future<void> _pumpUntil(WidgetTester tester, bool Function() condition) async {
  for (int i = 0; i < 60; i++) {
    await tester.pump(const Duration(milliseconds: 10));
    if (condition()) {
      return;
    }
  }
}

bool _hasCall(FakeBridge bridge, String name) =>
    bridge.calls.any((BridgeCall c) => c.name == name);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  testWidgets(
    'overview shows KPIs, charts and top lists; See all switches tab',
    (WidgetTester tester) async {
      await _openStats(tester, fixtureSummary());
      expect(find.text('Listening time'), findsOneWidget);
      expect(find.text('12 h'), findsWidgets);
      expect(find.text('340'), findsWidgets);
      expect(find.text('Activity'), findsOneWidget);
      expect(find.text('When you listen'), findsOneWidget);
      expect(find.text('Top tracks'), findsWidgets);
      expect(find.text('Fixture Track 0'), findsWidgets);
      expect(
        find.text('01'),
        findsWidgets,
        reason: 'ranked rows use the iced-style two-digit rank cell',
      );
      // Chart semantics carry the peak summary for screen readers.
      expect(
        find.bySemanticsLabel(
          RegExp(r'Activity chart: listening time per day'),
        ),
        findsOneWidget,
      );
      final Finder topTracksSeeAll = find.descendant(
        of: find.ancestor(
          of: find.text('Top tracks'),
          matching: find.byType(StatsPanel),
        ),
        matching: find.text('See all'),
      );
      await tester.ensureVisible(topTracksSeeAll);
      await tester.pumpAndSettle();
      await tester.tap(topTracksSeeAll);
      await tester.pumpAndSettle();
      expect(find.text('Fixture Track 5'), findsOneWidget);
      expect(
        containerOf(tester).read(statsControllerProvider).tab,
        StatsTab.tracks,
      );
    },
  );

  testWidgets('a ranked track row plays by id', (WidgetTester tester) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    await tester.scrollUntilVisible(
      find.text('Fixture Track 0'),
      300,
      scrollable: find.byType(Scrollable).first,
    );
    await tester.tap(find.text('Fixture Track 0').first);
    await tester.pump();
    expect(_hasCall(bridge, 'playTracks'), isTrue);
  });

  testWidgets('no listens yet: explanation plus the import action', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(
      tester,
      fixtureEmptySummary(),
      listensTotal: 0,
    );
    bridge.pickersError = MissingPluginException('no picker');
    expect(find.text('No listens yet'), findsOneWidget);
    expect(find.textContaining('half of a track'), findsOneWidget);
    await tester.tap(find.text('Import history…'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.widgetWithText(TextField, 'File path'),
      '/exports/music.jsonl',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Import history…').last);
    await _pumpUntil(
      tester,
      () => find.textContaining('Importing music.jsonl').evaluate().isNotEmpty,
    );
    expect(_hasCall(bridge, 'importListens'), isTrue);
    expect(find.textContaining('Importing music.jsonl'), findsOneWidget);
    bridge.emitImportDone(
      const ListenImportDone(
        files: <ImportFileReport>[
          ImportFileReport(name: 'music.jsonl', listens: 12, skipped: 0),
        ],
        added: 12,
        duplicates: 0,
        matched: 12,
      ),
    );
    await tester.pumpAndSettle();
    expect(find.textContaining('Importing music.jsonl'), findsNothing);
  });

  testWidgets('no listens yet: native file picker imports directly', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(
      tester,
      fixtureEmptySummary(),
      listensTotal: 0,
    );
    bridge.pickedHistoryFiles = <String>['/cache/picked/music.jsonl'];
    await tester.tap(find.text('Import history…'));
    await _pumpUntil(
      tester,
      () => find.textContaining('Importing music.jsonl').evaluate().isNotEmpty,
    );
    expect(_hasCall(bridge, 'pickListenHistoryFiles'), isTrue);
    expect(_hasCall(bridge, 'importListens'), isTrue);
    expect(find.widgetWithText(TextField, 'File path'), findsNothing);
  });

  testWidgets(
    'history off with no data: the turn-on state writes the setting',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _openStats(
        tester,
        fixtureEmptySummary(),
        listensTotal: 0,
        listeningStats: false,
      );
      expect(find.text('Listening history is off'), findsOneWidget);
      await tester.tap(find.text('Turn on listening history'));
      await tester.pumpAndSettle();
      expect(bridge.appSettings.listeningStats, isTrue);
      expect(find.text('Listening history is off'), findsNothing);
    },
  );

  testWidgets('history off with data: banner above the still-visible stats', (
    WidgetTester tester,
  ) async {
    await _openStats(tester, fixtureSummary(), listeningStats: false);
    expect(find.text('Listening history is off'), findsWidgets);
    expect(find.text('Listening time'), findsOneWidget);
  });

  testWidgets('a failed compute shows the error state and retry recovers', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: goldenLibrarySnapshot(),
    );
    bridge.listensTotalValue = 340;
    bridge.failStats = true;
    containerOf(tester).read(routerProvider).go(StatsRoutes.stats);
    await tester.pumpAndSettle();
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.text("Can't read your history"), findsOneWidget);
    bridge.failStats = false;
    await tester.tap(find.text('Try again'));
    // Bounded pumps: the retry's skeleton pulse never settles until the
    // compute is answered (WP5.19a).
    for (int i = 0; i < 20; i++) {
      await tester.pump(const Duration(milliseconds: 10));
    }
    bridge.answerLastRecap(fixtureSummary());
    await tester.pumpAndSettle();
    expect(find.text('Listening time'), findsOneWidget);
  });

  testWidgets('a picked month shows its chip and steppers move it', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    containerOf(tester)
        .read(statsControllerProvider.notifier)
        .setPeriod(const RecapPeriod.month(2026, 2));
    // Bounded pumps: the mismatch progress line never settles until answered.
    for (int i = 0; i < 50; i++) {
      await tester.pump(const Duration(milliseconds: 10));
      if (bridge.calls
              .where((BridgeCall c) => c.name == 'computeRecap')
              .length >=
          2) {
        break;
      }
    }
    bridge.answerLastRecap(
      fixtureSummary(period: const RecapPeriod.month(2026, 2)),
    );
    await tester.pumpAndSettle();
    expect(find.text('February 2026'), findsOneWidget);
    await tester.tap(find.byTooltip('Next month'));
    for (int i = 0; i < 50; i++) {
      await tester.pump(const Duration(milliseconds: 10));
      if (bridge.calls
              .where((BridgeCall c) => c.name == 'computeRecap')
              .length >=
          3) {
        break;
      }
    }
    bridge.answerLastRecap(
      fixtureSummary(period: const RecapPeriod.month(2026, 3)),
    );
    await tester.pumpAndSettle();
    expect(find.text('March 2026'), findsOneWidget);
  });

  testWidgets(
    'the due card opens the story; finishing it marks the recap seen',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _openStats(tester, fixtureSummary());
      const RecapPeriod due = RecapPeriod.month(2026, 2);
      bridge.emitRecapDue(due);
      await tester.pumpAndSettle();
      expect(find.text('February 2026 recap'), findsOneWidget);
      // The due compute is the last computeRecap call.
      bridge.answerLastRecap(fixtureSummary(period: due));
      await tester.pumpAndSettle();

      await tester.tap(find.widgetWithText(FilledButton, 'Open recap').first);
      // The story computes its own summary; its loading line never settles, so pump
      // with a budget until the compute is recorded, then answer it.
      await _pumpUntil(
        tester,
        () =>
            bridge.calls
                .where((BridgeCall c) => c.name == 'computeRecap')
                .length >=
            3,
      );
      bridge.answerLastRecap(fixtureSummary(period: due));
      await tester.pumpAndSettle();
      expect(find.textContaining('FEBRUARY 2026 RECAP'), findsOneWidget);

      // ArrowRight walks the slides; the focused story owns the keys.
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
      await tester.pumpAndSettle();
      expect(find.text('MINUTES LISTENED'), findsOneWidget);

      // Walk to the summary slide and finish with Done.
      for (int i = 0; i < 12; i++) {
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
        await tester.pump();
        if (find.text('Done').evaluate().isNotEmpty) {
          break;
        }
      }
      await tester.pumpAndSettle();
      expect(find.text('Done'), findsOneWidget);
      await tester.tap(find.text('Done'));
      await tester.pumpAndSettle();
      expect(bridge.markedRecapSeen, contains(due));
      expect(
        containerOf(tester)
            .read(routerProvider)
            .routerDelegate
            .currentConfiguration
            .uri
            .path,
        StatsRoutes.stats,
      );
    },
  );

  testWidgets('Esc closes the story mid-way without marking it seen', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    const RecapPeriod due = RecapPeriod.month(2026, 2);
    bridge.emitRecapDue(due);
    await tester.pumpAndSettle();
    bridge.answerLastRecap(fixtureSummary(period: due));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Open recap').first);
    await _pumpUntil(
      tester,
      () =>
          bridge.calls
              .where((BridgeCall c) => c.name == 'computeRecap')
              .length >=
          3,
    );
    bridge.answerLastRecap(fixtureSummary(period: due));
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(bridge.markedRecapSeen, isEmpty);
    expect(
      containerOf(tester)
          .read(routerProvider)
          .routerDelegate
          .currentConfiguration
          .uri
          .path,
      StatsRoutes.stats,
    );
  });

  testWidgets('dismissing the due card marks it seen', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    const RecapPeriod due = RecapPeriod.month(2026, 2);
    bridge.emitRecapDue(due);
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Dismiss recap'));
    await tester.pumpAndSettle();
    expect(bridge.markedRecapSeen, contains(due));
    expect(find.text('February 2026 recap'), findsNothing);
  });

  testWidgets('the History tab lists recent listens and removes a source', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    await tester.tap(find.text('History'));
    await tester.pumpAndSettle();
    for (int i = 0; i < 60; i++) {
      await tester.pump(const Duration(milliseconds: 10));
      if (bridge.calls
              .where((BridgeCall c) => c.name == 'computeRecap')
              .length >=
          2) {
        break;
      }
    }
    bridge.answerLastRecap(fixtureLifetimeSummary());
    await tester.pumpAndSettle();
    expect(find.text('Recent listens'), findsOneWidget);
    expect(find.text('Imported Tune'), findsOneWidget);
    await tester.scrollUntilVisible(
      find.text('Remove').first,
      200,
      scrollable: find.byType(Scrollable).first,
    );
    await tester.tap(find.text('Remove').first);
    await tester.pumpAndSettle();
    expect(find.text('Remove imported listens?'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Remove').last);
    await tester.pumpAndSettle();
    expect(_hasCall(bridge, 'clearListensSource'), isTrue);
  });

  testWidgets('compact width stacks the KPI grid and scrolls the tabs', (
    WidgetTester tester,
  ) async {
    await _openStats(tester, fixtureSummary(), size: const Size(400, 800));
    expect(find.text('Listening time'), findsOneWidget);
    expect(find.text('Overview'), findsOneWidget);
  });
}
