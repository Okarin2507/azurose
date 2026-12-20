/// Desktop Stats parity (WP-DESK-3): 24 dp gutters, crisp KPI cards, the
/// 2-column top-lists grid on wide windows (stacked on compact), and the
/// period-switch transition with animations on and with
/// `MediaQuery.disableAnimations` on.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:azurose/features/stats/presentation/sections/stats_body_section.dart';
import 'package:azurose/features/stats/presentation/sections/top_lists_section.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_kpi_grid.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_pane_switcher.dart';
import 'package:azurose/features/stats/presentation/widgets/stats_panel.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/golden_harness.dart';
import '../../support/pump_app.dart';
import 'stats_fixtures.dart';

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
    if (bridge.calls.any((BridgeCall call) => call.name == 'computeRecap')) {
      break;
    }
  }
  bridge.answerLastRecap(summary);
  await tester.pumpAndSettle();
  return bridge;
}

int _computeCount(FakeBridge bridge) =>
    bridge.calls.where((BridgeCall call) => call.name == 'computeRecap').length;

Future<void> _pumpUntil(WidgetTester tester, bool Function() condition) async {
  for (int i = 0; i < 60; i++) {
    await tester.pump(const Duration(milliseconds: 10));
    if (condition()) {
      return;
    }
  }
}

void main() {
  testWidgets('wide overview has a 2-column top-lists grid and tonal cards', (
    WidgetTester tester,
  ) async {
    await _openStats(tester, fixtureSummary());

    expect(find.byType(TopListsSection), findsOneWidget);
    final Offset artists = tester.getTopLeft(find.text('Top artists'));
    final Offset tracks = tester.getTopLeft(find.text('Top tracks'));
    final Offset albums = tester.getTopLeft(find.text('Top albums'));
    expect(tracks.dx, greaterThan(artists.dx));
    expect(tracks.dy, closeTo(artists.dy, 1));
    expect(albums.dx, closeTo(artists.dx, 1));
    expect(albums.dy, greaterThan(artists.dy));

    expect(
      find.descendant(
        of: find.byType(StatsPanel),
        matching: find.byType(Divider),
      ),
      findsWidgets,
    );

    expect(find.byType(StatsKpiGrid), findsOneWidget);
    final ThemeData theme = Theme.of(tester.element(find.byType(StatsKpiGrid)));
    final Card card = tester.widget(
      find
          .ancestor(
            of: find.text('Listening time'),
            matching: find.byType(Card),
          )
          .first,
    );
    expect(card.color, theme.colorScheme.surfaceContainerLow);
    final Text value = tester.widget(find.text('12 h').first);
    expect(value.style?.fontWeight, FontWeight.w700);
  });

  testWidgets('compact overview keeps the top lists stacked', (
    WidgetTester tester,
  ) async {
    await _openStats(tester, fixtureSummary(), size: const Size(400, 800));
    final Offset artists = tester.getTopLeft(find.text('Top artists'));
    final Offset tracks = tester.getTopLeft(find.text('Top tracks'));
    expect(tracks.dx, closeTo(artists.dx, 1));
    expect(tracks.dy, greaterThan(artists.dy));
  });

  testWidgets('switching period swaps body keys under the animated switcher', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());
    expect(
      find.descendant(
        of: find.byType(StatsPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) =>
              w is AnimatedSwitcher && w.duration == Durations.medium1,
        ),
      ),
      findsOneWidget,
    );

    Key? bodyKey() => tester
        .widget<KeyedSubtree>(
          find.byWidgetPredicate(
            (Widget w) =>
                w is KeyedSubtree && w.key is ValueKey<(StatsTab, RecapPeriod)>,
          ),
        )
        .key;
    expect(
      bodyKey(),
      const ValueKey<(StatsTab, RecapPeriod)>((
        StatsTab.overview,
        RecapPeriod.last4Weeks(),
      )),
    );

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
    expect(
      bodyKey(),
      const ValueKey<(StatsTab, RecapPeriod)>((
        StatsTab.overview,
        RecapPeriod.lifetime(),
      )),
    );
    expect(find.text('Top artists'), findsOneWidget);
  });

  testWidgets('disableAnimations snaps period changes', (
    WidgetTester tester,
  ) async {
    tester.binding.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      tester.binding.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    final FakeBridge bridge = await _openStats(tester, fixtureSummary());

    expect(
      find.descendant(
        of: find.byType(StatsPaneSwitcher),
        matching: find.byWidgetPredicate(
          (Widget w) =>
              w is AnimatedSwitcher && w.duration == Durations.medium1,
        ),
      ),
      findsNothing,
      reason: 'disableAnimations bypasses the transition entirely',
    );

    await tester.tap(find.text('Lifetime'));
    await _pumpUntil(tester, () => _computeCount(bridge) >= 2);
    bridge.answerLastRecap(
      fixtureSummary(period: const RecapPeriod.lifetime()),
    );
    await tester.pumpAndSettle();
    expect(find.byType(StatsBodySection), findsOneWidget);
    expect(
      containerOf(tester).read(statsControllerProvider).period,
      const RecapPeriod.lifetime(),
    );
  });
}
