/// Search-page goldens (WP4.5, WP5.12): grouped results on the wide
/// desktop the title bar owns, and the compact page that owns its field.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/search/search.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/golden_harness.dart';
import '../support/pump_app.dart';

const List<PlaylistHit> _goldenSearchPlaylists = <PlaylistHit>[
  PlaylistHit(id: 1, name: 'Afterglow Sessions', smart: false, trackCount: 12),
  PlaylistHit(id: 2, name: 'Golden Hour', smart: true),
];

Future<void> _searchForGolden(WidgetTester tester, GoldenApp app) async {
  containerOf(tester).read(routerProvider).go(SearchRoutes.search);
  await tester.pumpAndSettle();
  // The one-letter query matches most of the golden library (WP5.12).
  containerOf(tester).read(searchControllerProvider.notifier).setQuery('a');
  await tester.pump(const Duration(milliseconds: 250));
  await app.expectGolden(tester, 'search/search_page.png');
}

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('search page with grouped results, 1920x1080', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      artists: goldenArtists,
      libraryTracks: goldenTracks,
      searchPlaylists: _goldenSearchPlaylists,
    );
    await _searchForGolden(tester, app);
  });

  testWidgets('search page with grouped results, compact', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      artists: goldenArtists,
      libraryTracks: goldenTracks,
      searchPlaylists: _goldenSearchPlaylists,
    );
    containerOf(tester).read(routerProvider).go(SearchRoutes.search);
    await tester.pumpAndSettle();
    containerOf(tester).read(searchControllerProvider.notifier).setQuery('a');
    await tester.pump(const Duration(milliseconds: 250));
    await app.expectGolden(tester, 'search/search_compact.png');
  });
}
