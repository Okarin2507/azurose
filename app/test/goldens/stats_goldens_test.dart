/// Stats goldens (WP5.7): the overview at the primary desktop size and the other
/// window classes, the recap story's first slide, and the no-listens empty state.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/stats/stats.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../features/stats/stats_fixtures.dart';
import '../support/golden_harness.dart';
import '../support/pump_app.dart';

/// Opens Stats and answers the first compute with the fixture summary.
Future<GoldenApp> _statsGolden(
  WidgetTester tester, {
  required Size size,
  required RecapSummary summary,
  int listensTotal = 340,
}) async {
  final GoldenApp app = await pumpGoldenApp(
    tester,
    size: size,
    snapshot: goldenLibrarySnapshot(),
    albums: goldenAlbums,
    artists: goldenArtists,
    libraryTracks: goldenTracks,
    listensTotal: listensTotal,
  );
  containerOf(tester).read(routerProvider).go(StatsRoutes.stats);
  for (int i = 0; i < 50; i++) {
    await tester.pump(const Duration(milliseconds: 10));
    if (app.bridge.calls.any((c) => c.name == 'computeRecap')) {
      break;
    }
  }
  app.bridge.answerLastRecap(summary);
  await tester.pumpAndSettle();
  return app;
}

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('stats overview, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await _statsGolden(
      tester,
      size: desktopSize,
      summary: fixtureSummary(),
    );
    await app.expectGolden(tester, 'stats/stats_page.png');
  });

  testWidgets('stats overview, medium', (WidgetTester tester) async {
    final GoldenApp app = await _statsGolden(
      tester,
      size: mediumSize,
      summary: fixtureSummary(),
    );
    await app.expectGolden(tester, 'stats/stats_medium.png');
  });

  testWidgets('stats overview, compact', (WidgetTester tester) async {
    final GoldenApp app = await _statsGolden(
      tester,
      size: compactSize,
      summary: fixtureSummary(),
    );
    await app.expectGolden(tester, 'stats/stats_compact.png');
  });

  testWidgets('stats empty state, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await _statsGolden(
      tester,
      size: desktopSize,
      summary: fixtureEmptySummary(),
      listensTotal: 0,
    );
    await app.expectGolden(tester, 'stats/stats_empty.png');
  });

  testWidgets('recap story intro, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      artists: goldenArtists,
      libraryTracks: goldenTracks,
      listensTotal: 340,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(StatsRoutes.recapFor(const RecapPeriod.year(2026)));
    for (int i = 0; i < 50; i++) {
      await tester.pump(const Duration(milliseconds: 10));
      if (app.bridge.calls.any((c) => c.name == 'computeRecap')) {
        break;
      }
    }
    app.bridge.answerLastRecap(fixtureYearSummary());
    await tester.pumpAndSettle();
    await app.expectGolden(tester, 'stats/recap_story.png');
  });
}
