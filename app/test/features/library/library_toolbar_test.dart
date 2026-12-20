/// Compact Library header and collapsible toolbar (WP6.10): the summary,
/// full-width tabs and single-row compact toolbar, with chips/sort/view
/// revealed in place and a badge while a chip is active.
library;

import 'dart:convert';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_header.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

List<AlbumSummary> _albums(int count) => List<AlbumSummary>.generate(
  count,
  (int i) => AlbumSummary(
    key: 'Album $i\u001FArtist',
    name: 'Album $i',
    artist: 'Artist',
    year: 2024,
    trackCount: 2,
    durationS: 240,
  ),
);

Future<FakeBridge> _pumpLibrary(WidgetTester tester, {required Size size}) =>
    pumpApp(
      tester,
      size: size,
      snapshot: testSnapshot(
        libraryGeneration: 1,
        albumCount: 4,
        libraryTrackCount: 8,
      ),
      albums: _albums(4),
    );

void main() {
  testWidgets(
    'compact header shows the summary and tabs fill; toolbar collapses by default',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _pumpLibrary(
        tester,
        size: const Size(360, 800),
      );
      expect(find.text('4 albums · 8 tracks'), findsOneWidget);
      final TabBar bar = tester.widget<TabBar>(find.byType(TabBar));
      expect(bar.isScrollable, isFalse);
      expect(bar.tabAlignment, TabAlignment.fill);

      // The default compact row is filter + tune + Play.
      expect(find.text('Filter albums'), findsOneWidget);
      expect(find.byTooltip('Filters and sorting'), findsOneWidget);
      expect(find.byTooltip('Play the 4 albums shown'), findsOneWidget);
      expect(find.byType(FilterChip), findsNothing);
      expect(find.byType(DropdownMenu<LibrarySortField>), findsNothing);

      // The tune button reveals chips, sort, direction, view and Shuffle.
      await tester.tap(find.byTooltip('Filters and sorting'));
      await tester.pumpAndSettle();
      expect(find.byType(FilterChip), findsNWidgets(5));
      expect(find.byType(DropdownMenu<LibrarySortField>), findsOneWidget);
      expect(find.text('Shuffle'), findsOneWidget);
      expect(tester.takeException(), isNull);

      // Selecting a chip re-queries the engine and lights the badge.
      await tester.tap(find.widgetWithText(FilterChip, 'Favorites'));
      await tester.pumpAndSettle();
      final BridgeCall last = bridge.calls.lastWhere(
        (BridgeCall call) => call.name == 'albumsPage',
      );
      final AlbumFilter filter =
          (last.argument! as Map<String, Object>)['filter']! as AlbumFilter;
      expect(filter.favorites, isTrue);
      // Collapsing keeps the chip active: the tune button shows the badge dot.
      await tester.tap(
        find.descendant(
          of: find.byType(LibraryToolbar),
          matching: find.byTooltip('Close'),
        ),
      );
      await tester.pumpAndSettle();
      final Badge badge = tester.widget<Badge>(
        find.descendant(
          of: find.byTooltip('Filters and sorting'),
          matching: find.byType(Badge),
        ),
      );
      expect(badge.isLabelVisible, isTrue);
    },
  );

  testWidgets('wide desktop uses the single-row D-33 header', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester, size: const Size(1000, 800));
    // The top bar owns Albums / Tracks / Artists; the page has no heading
    // and no in-page TabBar on desktop.
    expect(find.byType(TabBar), findsNothing);
    expect(find.byType(DesktopLibraryHeader), findsOneWidget);
    expect(find.text('Play'), findsOneWidget);
    expect(find.text('Shuffle'), findsOneWidget);
    expect(find.textContaining('Sort:'), findsOneWidget);
    expect(find.byTooltip('Filters and sorting'), findsOneWidget);
    // Clean default row: filter field, chips and view toggle stay tucked away.
    final Finder inHeader = find.descendant(
      of: find.byType(DesktopLibraryHeader),
      matching: find.byType(TextField),
    );
    expect(inHeader, findsNothing);
    expect(find.byType(FilterChip), findsNothing);
    expect(find.byType(SegmentedButton<LibraryViewMode>), findsNothing);

    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pumpAndSettle();
    expect(find.byType(FilterChip), findsNWidgets(5));
    expect(find.text('Filter albums'), findsOneWidget);
    expect(find.byType(SegmentedButton<LibraryViewMode>), findsOneWidget);
  });

  testWidgets('expanded compact toolbar fits 360x800 at 200% text scale', (
    WidgetTester tester,
  ) async {
    tester.platformDispatcher.textScaleFactorTestValue = 2.0;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await _pumpLibrary(tester, size: const Size(360, 800));
    expect(tester.takeException(), isNull);
    await tester.tap(find.byTooltip('Filters and sorting'));
    await tester.pumpAndSettle();
    expect(find.byType(FilterChip), findsNWidgets(5));
    expect(tester.takeException(), isNull);
  });

  testWidgets('Vietnamese compact header and toolbar fit 360x800 at 200%', (
    WidgetTester tester,
  ) async {
    tester.platformDispatcher.textScaleFactorTestValue = 2.0;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await pumpApp(
      tester,
      size: const Size(360, 800),
      uiState: <String, String>{'ui.locale': jsonEncode('vi')},
      snapshot: testSnapshot(
        libraryGeneration: 1,
        albumCount: 4,
        libraryTrackCount: 8,
      ),
      albums: _albums(4),
    );
    expect(tester.takeException(), isNull);
    await tester.tap(find.byTooltip('Bộ lọc và sắp xếp'));
    await tester.pumpAndSettle();
    expect(find.byType(FilterChip), findsNWidgets(5));
    expect(tester.takeException(), isNull);
  });
}
