/// Library and album-detail goldens (WP4.5): populated grid light/dark at the primary desktop
/// size, the compact grid, the empty and loading states, and album detail at both ends.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/features/library/library.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/golden_harness.dart';
import '../support/pump_app.dart';

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('album grid, light, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'library/album_grid_light.png');
  });

  testWidgets('album grid, dark, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      theme: testThemeDark,
    );

    await app.expectGolden(tester, 'library/album_grid_dark.png');
  });

  testWidgets('album grid, compact light', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'library/album_grid_compact_light.png');
  });

  testWidgets('empty library state', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: testSnapshot(libraryGeneration: 1),
    );

    await app.expectGolden(tester, 'library/album_grid_empty.png');
  });

  testWidgets('library loading state', (WidgetTester tester) async {
    // Generation 0 is the attach snapshot before the engine finished reading library.json: the
    // grid deliberately shows chrome only, not an empty-library message (UX_SPEC §8.1).
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: testSnapshot(libraryGeneration: 0),
    );

    await app.expectGolden(tester, 'library/album_grid_loading.png');
  });

  testWidgets('album detail, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      albumTracks: goldenAlbumTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(goldenAlbums.first.key));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/album_detail.png');
  });

  testWidgets('album detail, dark, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      albumTracks: goldenAlbumTracks,
      theme: testThemeDark,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(goldenAlbums.first.key));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/album_detail_dark.png');
  });

  testWidgets('album detail, compact', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      albumTracks: goldenAlbumTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(goldenAlbums.first.key));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/album_detail_compact.png');
  });

  testWidgets('artists tab list-detail, 1920x1080', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      artists: goldenArtists,
      albumTracks: goldenAlbumTracks,
      artistTracks: goldenArtistTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.libraryTab('artists'));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/library_artists.png');
  });

  testWidgets('tracks tab, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      libraryTracks: goldenLibraryTracks,
      albumTracks: goldenAlbumTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.libraryTab('tracks'));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/library_tracks.png');
  });

  testWidgets('tracks tab, compact', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      libraryTracks: goldenLibraryTracks,
      albumTracks: goldenAlbumTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.libraryTab('tracks'));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/library_tracks_compact.png');
  });

  testWidgets('artist detail, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      artists: goldenArtists,
      albumTracks: goldenAlbumTracks,
      artistTracks: goldenArtistTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.artist(goldenArtists.first.key));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/artist_detail.png');
  });

  testWidgets('artist detail, compact', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      artists: goldenArtists,
      albumTracks: goldenAlbumTracks,
      artistTracks: goldenArtistTracks,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.artist(goldenArtists.first.key));
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'library/artist_detail_compact.png');
  });
}
