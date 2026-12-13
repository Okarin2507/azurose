/// Library → Albums: the card's two actions (I8) and the reload that must keep the grid (I5).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/widgets/album_card.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

List<AlbumSummary> _albums(int count, {String prefix = 'Album'}) =>
    List<AlbumSummary>.generate(
      count,
      (int i) => AlbumSummary(
        key: '$prefix $i\u001FArtist',
        name: '$prefix $i',
        artist: 'Artist',
        year: 2020,
        trackCount: 1,
        durationS: 60,
      ),
    );

void main() {
  testWidgets('an album card opens its page instead of playing it', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{
        testAlbum.key: <TrackRow>[testTrackRow],
      },
    );

    await tester.tap(find.text('Album'));
    await tester.pumpAndSettle();

    expect(find.byType(AlbumDetailPage), findsOneWidget);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'playAlbum'),
      isEmpty,
    );
  });

  testWidgets('the card play button plays the album and does not navigate', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{
        testAlbum.key: <TrackRow>[testTrackRow],
      },
    );

    final Finder cardPlay = find.descendant(
      of: find.byType(AlbumCard),
      matching: find.byIcon(AzuroseIcons.playArrow),
    );
    expect(cardPlay, findsOneWidget);
    await tester.tap(cardPlay);
    await tester.pumpAndSettle();

    final List<BridgeCall> plays = bridge.calls
        .where((BridgeCall call) => call.name == 'playAlbum')
        .toList(growable: false);
    expect(plays, hasLength(1));
    expect(plays.single.argument, testAlbum.key);
    expect(find.byType(AlbumDetailPage), findsNothing);
  });

  testWidgets(
    'a library generation bump keeps the grid and its scroll offset',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        albums: _albums(60),
      );

      await tester.drag(find.byType(GridView), const Offset(0, -600));
      await tester.pumpAndSettle();
      final ScrollableState scrollable = tester.state<ScrollableState>(
        find.descendant(
          of: find.byType(GridView),
          matching: find.byType(Scrollable),
        ),
      );
      final double offset = scrollable.position.pixels;
      expect(offset, greaterThan(0));

      bridge.albumPageGate = Completer<void>();
      bridge.setSnapshot(testSnapshot(libraryGeneration: 2));
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          libraryMeta: LibraryMeta(
            generation: 2,
            albumCount: 60,
            trackCount: 60,
            restoredFromBackup: false,
          ),
        ),
      );
      await tester.pump();

      expect(
        find.byType(AlbumCard),
        findsWidgets,
        reason: 'the reload keeps the previous rows (skipLoadingOnReload)',
      );
      expect(find.text('Library is empty'), findsNothing);
      expect(scrollable.position.pixels, closeTo(offset, 0.5));

      bridge.albumPageGate!.complete();
      await tester.pumpAndSettle();

      expect(find.byType(AlbumCard), findsWidgets);
      expect(
        scrollable.position.pixels,
        closeTo(offset, 0.5),
        reason: 'the grid is not reset to the top',
      );
      expect(
        tester
            .widgetList<AlbumCard>(find.byType(AlbumCard))
            .every((AlbumCard card) => card.album.name.startsWith('Album')),
        isTrue,
      );
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'albumsPage'),
        isNotEmpty,
      );
    },
  );
}
