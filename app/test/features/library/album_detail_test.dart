/// Album detail (S3): the P4 track list and its play actions.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const TrackRow _secondTrack = TrackRow(
  key: '/music/two.flac',
  title: 'Two',
  artist: 'Artist',
  album: 'Album',
  durationS: 200,
  trackNumber: 2,
  discNumber: 1,
);

Future<FakeBridge> _pumpAlbumPage(WidgetTester tester) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: const Size(1000, 800),
    snapshot: testSnapshot(current: testTrack, durationS: 240),
    albumTracks: <String, List<TrackRow>>{
      testAlbum.key: <TrackRow>[testTrackRow, _secondTrack],
    },
  );
  containerOf(tester)
      .read(routerProvider)
      .go(LibraryRoutes.album(testAlbum.key));
  await tester.pumpAndSettle();
  return bridge;
}

void main() {
  testWidgets('the album page lists its tracks and plays from a row', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpAlbumPage(tester);

    expect(find.byType(AlbumDetailPage), findsOneWidget);
    expect(
      find.text('Album'),
      findsOneWidget,
      reason: 'the app bar names the album',
    );
    expect(find.text('One'), findsWidgets);
    expect(find.text('Two'), findsOneWidget);

    await tester.tap(find.text('Two'));
    await tester.pumpAndSettle();

    final List<BridgeCall> plays = bridge.calls
        .where((BridgeCall call) => call.name == 'playAlbum')
        .toList(growable: false);
    expect(plays, hasLength(1));
    expect(plays.single.argument, <String, Object>{
      'key': testAlbum.key,
      'start': 1,
    });
  });

  testWidgets('the album page play button plays from the start', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpAlbumPage(tester);

    await tester.tap(
      find
          .descendant(
            of: find.byType(AppBar),
            matching: find.byType(IconButton),
          )
          .last,
    );
    await tester.pumpAndSettle();

    final List<BridgeCall> plays = bridge.calls
        .where((BridgeCall call) => call.name == 'playAlbum')
        .toList(growable: false);
    expect(plays, hasLength(1));
    expect(plays.single.argument, testAlbum.key);
  });

  testWidgets('an album with no tracks shows the empty state after the load', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(testAlbum.key));
    await tester.pumpAndSettle();

    expect(find.text('This album has no tracks'), findsOneWidget);
  });

  testWidgets('a long album pages past the first bridge page when scrolled', (
    WidgetTester tester,
  ) async {
    final List<TrackRow> longAlbum = List<TrackRow>.generate(
      600,
      (int i) => TrackRow(
        key: '/music/long-$i.flac',
        title: 'Long track $i',
        artist: 'Artist',
        album: 'Album',
        durationS: 60,
        trackNumber: i + 1,
        discNumber: 1,
      ),
    );
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albumTracks: <String, List<TrackRow>>{testAlbum.key: longAlbum},
    );
    containerOf(tester)
        .read(routerProvider)
        .go(LibraryRoutes.album(testAlbum.key));
    await tester.pumpAndSettle();

    final provider = albumTracksProvider(testAlbum.key);
    expect(
      containerOf(tester).read(provider).value!.tracks,
      hasLength(AlbumTracksController.pageSize),
    );

    final ScrollableState scrollable = tester.state<ScrollableState>(
      find.descendant(
        of: find.byType(ListView),
        matching: find.byType(Scrollable),
      ),
    );
    scrollable.position.jumpTo(scrollable.position.maxScrollExtent);
    await tester.pumpAndSettle();
    await tester.pumpAndSettle();

    expect(
      containerOf(tester).read(provider).value!.tracks,
      hasLength(600),
      reason: 'the near-end notification loaded the second page',
    );
    final List<int> offsets = bridge.calls
        .where((BridgeCall call) => call.name == 'tracksPage')
        .map(
          (BridgeCall call) =>
              (call.argument! as Map<String, Object>)['offset']! as int,
        )
        .toList(growable: false);
    expect(offsets, <int>[0, 500]);
  });
}
