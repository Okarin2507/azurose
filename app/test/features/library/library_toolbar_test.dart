/// Compact Library header and toolbar (WP6.10, WP6.11): the Compose 1.0.1
/// header (Azurose title, summary, Stats / Rescan / Sort), no toolbar below
/// the tabs by default, a clearable strip only while filtered, and the wide
/// toolbar unchanged.
library;

import 'dart:convert';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/presentation/widgets/compact_library_header.dart';
import 'package:azurose/features/library/presentation/widgets/desktop_library_header.dart';
import 'package:azurose/features/library/presentation/widgets/library_toolbar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/theme/build_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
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

Future<FakeBridge> _pumpHeader(
  WidgetTester tester, {
  Size size = const Size(360, 800),
  String locale = 'en',
  bool showStatsAction = true,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: testSnapshot(
      libraryGeneration: 1,
      albumCount: 4,
      libraryTrackCount: 8,
    ),
    albums: _albums(4),
  );
  addTearDown(bridge.dispose);
  final GoRouter router = GoRouter(
    initialLocation: '/',
    routes: <RouteBase>[
      GoRoute(
        path: '/',
        builder: (BuildContext context, GoRouterState state) => Scaffold(
          body: CompactLibraryHeader(showStatsAction: showStatsAction),
        ),
      ),
      GoRoute(
        path: '/search',
        builder: (BuildContext context, GoRouterState state) =>
            const Scaffold(body: Text('search route')),
      ),
    ],
  );
  addTearDown(router.dispose);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
      child: MaterialApp.router(
        theme: buildTheme(
          seed: const Color(0xFF6750A4),
          brightness: Brightness.light,
        ),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        locale: Locale(locale),
        routerConfig: router,
      ),
    ),
  );
  await tester.pumpAndSettle();
  return bridge;
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets(
    'compact Library hides the toolbar and starts the grid below the tabs',
    (WidgetTester tester) async {
      await _pumpLibrary(tester, size: const Size(360, 800));
      expect(find.text('4 albums · 8 tracks'), findsOneWidget);
      final TabBar bar = tester.widget<TabBar>(find.byType(TabBar));
      expect(bar.isScrollable, isFalse);
      expect(bar.tabAlignment, TabAlignment.fill);

      // Compose 1.0.1: no filter field, tune/Play row, chips or sort menu.
      expect(find.text('Filter albums'), findsNothing);
      expect(find.byTooltip('Filters and sorting'), findsNothing);
      expect(find.byTooltip('Play the 4 albums shown'), findsNothing);
      expect(find.byType(FilterChip), findsNothing);
      expect(find.byType(DropdownMenu<LibrarySortField>), findsNothing);

      final double tabsBottom = tester.getBottomLeft(find.byType(TabBar)).dy;
      final double gridTop = tester.getTopLeft(find.byType(GridView)).dy;
      expect(gridTop - tabsBottom, lessThanOrEqualTo(1.0));
      expect(tester.takeException(), isNull);
    },
  );

  testWidgets(
    'compact Library shows a clearable strip while a chip is active',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _pumpLibrary(
        tester,
        size: const Size(360, 800),
      );
      containerOf(tester)
          .read(albumsProvider.notifier)
          .setQuery(filter: const AlbumFilter(favorites: true));
      await tester.pumpAndSettle();
      expect(find.text('Filtered'), findsOneWidget);
      expect(find.byType(InputChip), findsOneWidget);
      await tester.tap(find.byTooltip('Clear filter'));
      await tester.pumpAndSettle();
      expect(find.text('Filtered'), findsNothing);
      expect(find.byType(InputChip), findsNothing);
      final BridgeCall last = _calls(bridge, 'albumsPage').last;
      final AlbumFilter filter =
          (last.argument! as Map<String, Object>)['filter']! as AlbumFilter;
      expect(filter.hasActiveQuery, isFalse);
    },
  );

  testWidgets('compact LibraryToolbar shrink vs a filter text clear strip', (
    WidgetTester tester,
  ) async {
    final TextEditingController controller = TextEditingController();
    addTearDown(controller.dispose);
    int cleared = 0;
    Widget host() => MaterialApp(
      theme: buildTheme(
        seed: const Color(0xFF6750A4),
        brightness: Brightness.light,
      ),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      locale: const Locale('en'),
      home: Scaffold(
        body: SizedBox(
          width: 360,
          child: LibraryToolbar(
            filterController: controller,
            filterHint: 'Filter albums',
            onFilterChanged: (_) {},
            onClearFilter: () => cleared++,
            sort: LibrarySort.addedDesc,
            onSortChanged: (_) {},
          ),
        ),
      ),
    );
    await tester.pumpWidget(host());
    expect(find.byType(TextField), findsNothing);
    expect(find.byType(InputChip), findsNothing);

    controller.text = 'lantern';
    await tester.pump();
    expect(find.text('Filtered'), findsOneWidget);
    await tester.tap(find.byTooltip('Clear filter'));
    await tester.pump();
    expect(controller.text, isEmpty);
    expect(cleared, 1);
    await tester.pump();
    expect(find.byType(InputChip), findsNothing);
  });

  testWidgets('wide desktop uses the single-row D-33 header without filter', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester, size: const Size(1000, 800));
    // The top bar owns Albums / Tracks / Artists; the page has no heading
    // and no in-page TabBar on desktop.
    expect(find.byType(TabBar), findsNothing);
    expect(find.byType(DesktopLibraryHeader), findsOneWidget);
    expect(find.text('Play'), findsNothing);
    expect(find.text('Shuffle'), findsOneWidget);
    expect(find.textContaining('Sort:'), findsOneWidget);
    expect(find.byTooltip('Filters and sorting'), findsNothing);
    final Finder inHeader = find.descendant(
      of: find.byType(DesktopLibraryHeader),
      matching: find.byType(TextField),
    );
    expect(inHeader, findsNothing);
    expect(find.byType(FilterChip), findsNothing);
    expect(find.byType(SegmentedButton<LibraryViewMode>), findsNothing);
  });

  testWidgets('DesktopLibraryHeader shows field-aware sort direction labels', (
    WidgetTester tester,
  ) async {
    final TextEditingController controller = TextEditingController();
    addTearDown(controller.dispose);
    LibrarySort sort = LibrarySort.addedDesc;
    await tester.pumpWidget(
      StatefulBuilder(
        builder: (BuildContext context, StateSetter setState) => MaterialApp(
          theme: buildTheme(
            seed: const Color(0xFF6750A4),
            brightness: Brightness.light,
          ),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          locale: const Locale('en'),
          home: Scaffold(
            body: DesktopLibraryHeader(
              filterController: controller,
              filterHint: 'Filter albums',
              onFilterChanged: (_) {},
              onClearFilter: () {},
              sort: sort,
              onSortChanged: (LibrarySort next) => setState(() => sort = next),
            ),
          ),
        ),
      ),
    );
    expect(find.text('Newest'), findsOneWidget);
    await tester.tap(find.text('Newest'));
    await tester.pumpAndSettle();
    expect(find.text('Oldest'), findsOneWidget);

    await tester.tap(find.textContaining('Sort:'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Name'));
    await tester.pumpAndSettle();
    expect(find.text('A–Z'), findsOneWidget);
    await tester.tap(find.text('A–Z'));
    await tester.pumpAndSettle();
    expect(find.text('Z–A'), findsOneWidget);

    await tester.tap(find.textContaining('Sort:'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Play count'));
    await tester.pumpAndSettle();
    expect(find.text('Most'), findsOneWidget);
    await tester.tap(find.text('Most'));
    await tester.pumpAndSettle();
    expect(find.text('Fewest'), findsOneWidget);
  });

  group('CompactLibraryHeader (Compose 1.0.1)', () {
    testWidgets('shows Azurose, summary, Search, Rescan and Sort actions', (
      WidgetTester tester,
    ) async {
      await _pumpHeader(tester);
      expect(
        find.descendant(
          of: find.byType(CompactLibraryHeader),
          matching: find.text('Azurose'),
        ),
        findsOneWidget,
      );
      expect(find.text('4 albums · 8 tracks'), findsOneWidget);
      expect(find.byTooltip('Search'), findsOneWidget);
      expect(find.byTooltip('Rescan library'), findsOneWidget);
      expect(find.byTooltip('Sort albums'), findsOneWidget);
      expect(find.byIcon(AzuroseIcons.refresh), findsOneWidget);

      await tester.tap(find.byTooltip('Search'));
      await tester.pumpAndSettle();
      expect(find.text('search route'), findsOneWidget);
    });

    testWidgets('Rescan sends rescanLibrary and disables while scanning', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpHeader(tester);
      await tester.tap(find.byTooltip('Rescan library'));
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'rescanLibrary'), hasLength(1));

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          scanProgress: ScanProgress(phase: 'scanning', scanned: 1, total: 4),
        ),
      );
      await tester.pumpAndSettle();
      final IconButton refresh = tester.widget<IconButton>(
        find.widgetWithIcon(IconButton, AzuroseIcons.refresh),
      );
      expect(refresh.onPressed, isNull);
    });

    testWidgets('Sort menu lists every sort plus direction and highlights it', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpHeader(tester);
      final AppLocalizations l10n = lookupAppLocalizations(const Locale('en'));
      final ColorScheme scheme = Theme.of(
        tester.element(find.byType(CompactLibraryHeader)),
      ).colorScheme;
      await tester.tap(find.byTooltip('Sort albums'));
      await tester.pumpAndSettle();
      for (final String label in <String>[
        l10n.librarySortDateAdded,
        l10n.librarySortName,
        l10n.librarySortArtist,
        l10n.librarySortYear,
        l10n.librarySortLastPlayed,
        l10n.librarySortPlayCount,
        l10n.librarySortAscending,
        l10n.librarySortDescending,
      ]) {
        expect(find.text(label), findsOneWidget, reason: label);
      }
      final Text active = tester.widget<Text>(
        find.text(l10n.librarySortDateAdded),
      );
      expect(active.style?.color, scheme.primary);
      expect(active.style?.fontWeight, FontWeight.w600);

      await tester.tap(find.text(l10n.librarySortName));
      await tester.pumpAndSettle();
      BridgeCall last = _calls(bridge, 'albumsPage').last;
      expect(
        (last.argument! as Map<String, Object>)['sort'],
        LibrarySort.nameDesc,
      );

      await tester.tap(find.byTooltip('Sort albums'));
      await tester.pumpAndSettle();
      await tester.tap(find.text(l10n.librarySortAscending));
      await tester.pumpAndSettle();
      last = _calls(bridge, 'albumsPage').last;
      expect(
        (last.argument! as Map<String, Object>)['sort'],
        LibrarySort.nameAsc,
      );
    });

    for (final (String locale, String summary) in <(String, String)>[
      ('en', '4 albums · 8 tracks'),
      ('vi', '4 album · 8 bài hát'),
    ]) {
      testWidgets('fits 360x800 at 200% text scale ($locale)', (
        WidgetTester tester,
      ) async {
        tester.platformDispatcher.textScaleFactorTestValue = 2.0;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        await _pumpHeader(tester, locale: locale);
        expect(
          find.descendant(
            of: find.byType(CompactLibraryHeader),
            matching: find.text('Azurose'),
          ),
          findsOneWidget,
        );
        expect(find.text(summary), findsOneWidget);
        expect(tester.takeException(), isNull);
        await tester.tap(
          find.byTooltip(locale == 'vi' ? 'Sắp xếp album' : 'Sort albums'),
        );
        await tester.pumpAndSettle();
        expect(tester.takeException(), isNull);
      });
    }
  });

  testWidgets('Vietnamese compact default has no toolbar overflow at 2x', (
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
    expect(find.byType(CompactLibraryHeader), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(CompactLibraryHeader),
        matching: find.text('Azurose'),
      ),
      findsOneWidget,
    );
    expect(find.byType(FilterChip), findsNothing);
  });
}
