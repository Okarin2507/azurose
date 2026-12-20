/// Desktop Search visual + transition parity (WP-DESK-2): section headings
/// with counts, centered max-width results, and the animated state swap that
/// honours disableAnimations.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/search/presentation/sections/search_group_section.dart';
import 'package:azurose/features/search/presentation/sections/search_results_section.dart';
import 'package:azurose/features/search/search.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/pump_app.dart';

TrackRow _track(String title) => TrackRow(
  key: '/music/$title.flac',
  title: title,
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 16,
  sampleRate: 44100,
);

const AlbumSummary _album = AlbumSummary(
  key: 'Bloom\u001FAster',
  name: 'Bloom',
  artist: 'Aster',
  year: 2024,
  trackCount: 2,
  durationS: 400,
);

Future<void> _pumpSearch(
  WidgetTester tester, {
  AppSettings? settings,
}) async {
  await pumpApp(
    tester,
    size: const Size(1000, 800),
    albums: const <AlbumSummary>[_album],
    libraryTracks: <TrackRow>[_track('Aster One'), _track('Aster Two')],
    settings: settings,
  );
  containerOf(tester).read(routerProvider).go(SearchRoutes.search);
  await tester.pumpAndSettle();
}

Future<void> _type(WidgetTester tester, String text) async {
  await tester.enterText(find.byType(SearchBar).first, text);
  await tester.pump(const Duration(milliseconds: 250));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('wide search uses crisp headings and a capped content column', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester);
    await _type(tester, 'aster');

    expect(find.text('Tracks (2)'), findsOneWidget);
    final Text heading = tester.widget<Text>(find.text('Tracks (2)'));
    final ColorScheme scheme = Theme.of(
      tester.element(find.byType(SearchResultsSection)),
    ).colorScheme;
    expect(heading.style?.fontWeight, FontWeight.w700);
    expect(heading.style?.color, scheme.onSurfaceVariant);

    final Finder group = find.byType(SearchGroupSection).first;
    final Padding padding = tester.widget<Padding>(
      find.descendant(of: group, matching: find.byType(Padding)).first,
    );
    expect(padding.padding, const EdgeInsets.fromLTRB(24, 20, 24, 8));

    final Iterable<ConstrainedBox> boxes = tester.widgetList<ConstrainedBox>(
      find.descendant(
        of: find.byType(SearchResultsSection),
        matching: find.byType(ConstrainedBox),
      ),
    );
    expect(
      boxes.any(
        (ConstrainedBox box) => box.constraints.maxWidth == 1168,
      ),
      isTrue,
      reason: 'wide content is capped at ~1120 dp plus 24 dp gutters',
    );
  });

  testWidgets('wide search animates between results and idle states', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester);
    final AnimatedSwitcher switcher = tester.widget<AnimatedSwitcher>(
      find.descendant(
        of: find.byType(SearchResultsSection),
        matching: find.byType(AnimatedSwitcher),
      ),
    );
    expect(switcher.duration, const Duration(milliseconds: 220));

    await _type(tester, 'aster');
    expect(find.text('Tracks (2)'), findsOneWidget);

    Finder idleHint() => find.descendant(
      of: find.byType(SearchResultsSection),
      matching: find.text('Search your library'),
    );
    await tester.enterText(find.byType(SearchBar).first, '');
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    expect(
      idleHint(),
      findsOneWidget,
      reason: 'the incoming idle state is built during the fade',
    );
    expect(
      find.text('Tracks (2)'),
      findsOneWidget,
      reason: 'the outgoing results stay mounted while fading out',
    );
    await tester.pumpAndSettle();
    expect(find.text('Tracks (2)'), findsNothing);
  });

  testWidgets('search state swap snaps when animations are disabled', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(
      tester,
      settings: AppSettings.defaults().copyWith(enableAnimations: false),
    );
    expect(
      MediaQuery.disableAnimationsOf(
        tester.element(find.byType(SearchResultsSection)),
      ),
      isTrue,
    );
    final AnimatedSwitcher switcher = tester.widget<AnimatedSwitcher>(
      find.descendant(
        of: find.byType(SearchResultsSection),
        matching: find.byType(AnimatedSwitcher),
      ),
    );
    expect(switcher.duration, Duration.zero);

    await _type(tester, 'aster');
    expect(find.text('Tracks (2)'), findsOneWidget);
    await tester.enterText(find.byType(SearchBar).first, '');
    await tester.pumpAndSettle();
    expect(find.text('Tracks (2)'), findsNothing);
    expect(
      find.descendant(
        of: find.byType(SearchResultsSection),
        matching: find.text('Search your library'),
      ),
      findsOneWidget,
    );
  });
}
