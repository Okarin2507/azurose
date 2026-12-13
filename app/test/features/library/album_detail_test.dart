/// Album detail (S3): the P4 track list and its play actions.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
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
}
