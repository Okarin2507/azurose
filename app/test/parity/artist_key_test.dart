/// WP5.11 parity: the library's Go-to-artist links use the engine's `artist_key`
/// DTO field (Appendix B "browse albums/artists/tracks, detail views").
///
/// WP5.12 review carry-over: `features/library` used to fold the artist name in
/// Dart (`libraryArtistKey`), which diverged from the engine (`feat.`, `İ`,
/// final `ς`). The DTO key is now the only source; these tests fail if the Dart
/// derivation comes back, because the fake keys never look like a folded name.
@TestOn('vm')
library;

import 'dart:ui' show PointerDeviceKind;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/pump_app.dart';

const AlbumSummary _album = AlbumSummary(
  key: 'album-key',
  name: 'Album',
  artist: 'Beyoncé',
  artistKey: 'engine-beyonce',
  year: 2020,
  trackCount: 1,
  durationS: 240,
);

const TrackRow _track = TrackRow(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Beyoncé',
  artistKey: 'engine-beyonce',
  album: 'Album',
  durationS: 240,
  trackNumber: 1,
  discNumber: 1,
);

String _path(WidgetTester tester) =>
    containerOf(tester)
        .read(routerProvider)
        .routerDelegate
        .currentConfiguration
        .uri
        .path;

void main() {
  testWidgets('an album card links with the engine artist key', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      albums: const <AlbumSummary>[_album],
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
    await tester.pumpAndSettle();

    // The card's actions (and its ⋮ button) appear on hover.
    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(AlbumCard)));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
    await tester.pumpAndSettle();
    expect(find.text('Go to artist'), findsOneWidget);
    await tester.tap(find.text('Go to artist'));
    await tester.pumpAndSettle();

    expect(
      _path(tester),
      '/library/artists/engine-beyonce',
      reason: 'the engine key, not a Dart-recomputed lowercase of the name',
    );
  });

  testWidgets('an album-detail track row links with the engine artist key', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      albumTracks: <String, List<TrackRow>>{
        _album.key: const <TrackRow>[_track],
      },
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(_album.key));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(AzuroseIcons.moreVert).last);
    await tester.pumpAndSettle();
    expect(find.text('Go to artist'), findsOneWidget);
    await tester.tap(find.text('Go to artist'));
    await tester.pumpAndSettle();

    expect(_path(tester), '/library/artists/engine-beyonce');
  });

  testWidgets('a collaboration with no engine key hides the artist link', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      albumTracks: <String, List<TrackRow>>{
        _album.key: const <TrackRow>[
          TrackRow(
            key: '/music/two.flac',
            title: 'Two',
            artist: 'A & B',
            album: 'Album',
            durationS: 180,
            trackNumber: 1,
            discNumber: 1,
          ),
        ],
      },
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(_album.key));
    await tester.pumpAndSettle();

    // The track row's menu opens with the other entries, but no artist link.
    await tester.tap(find.byIcon(AzuroseIcons.moreVert).last);
    await tester.pumpAndSettle();
    expect(find.text('Go to artist'), findsNothing);
    expect(find.text('Add to playlist…'), findsWidgets);
  });

  testWidgets(
    'album detail header uses summary.artistKey and does not fall back to first track on a collaboration album',
    (WidgetTester tester) async {
      const AlbumSummary collabAlbum = AlbumSummary(
        key: 'collab-album',
        name: 'Duet',
        artist: 'Alice & Bob',
        year: 2024,
        trackCount: 1,
        durationS: 240,
      );
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        albums: const <AlbumSummary>[collabAlbum],
        albumTracks: <String, List<TrackRow>>{
          collabAlbum.key: const <TrackRow>[_track],
        },
      );
      // Visit library first so the album summary is cached, then open the album.
      containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
      await tester.pumpAndSettle();
      containerOf(tester)
          .read(routerProvider)
          .go(LibraryRoutes.album(collabAlbum.key));
      await tester.pumpAndSettle();

      // Header overflow menu (first moreVert) must NOT link to the solo first track's artist.
      await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
      await tester.pumpAndSettle();
      expect(find.text('Go to artist'), findsNothing);
    },
  );

  testWidgets('album detail header links with summary.artistKey when present', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: const <AlbumSummary>[_album],
      albumTracks: <String, List<TrackRow>>{
        _album.key: const <TrackRow>[_track],
      },
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
    await tester.pumpAndSettle();
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(_album.key));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
    await tester.pumpAndSettle();
    expect(find.text('Go to artist'), findsOneWidget);
    await tester.tap(find.text('Go to artist'));
    await tester.pumpAndSettle();
    expect(_path(tester), '/library/artists/engine-beyonce');
  });

  testWidgets('tracks tab row links with the engine artist key', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      libraryTracks: const <TrackRow>[_track],
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
    await tester.pumpAndSettle();
    expect(find.text('Go to artist'), findsOneWidget);
    await tester.tap(find.text('Go to artist'));
    await tester.pumpAndSettle();
    expect(_path(tester), '/library/artists/engine-beyonce');
  });
}
