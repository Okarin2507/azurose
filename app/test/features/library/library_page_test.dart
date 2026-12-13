/// Library → Albums: the card's two actions (I8) and the reload that must keep the grid (I5).
library;

import 'dart:async';
import 'dart:ui' show PointerDeviceKind;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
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
  testWidgets(
    'startup keeps the grid blank until the engine loaded its library',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(libraryGeneration: 0),
      );

      expect(
        find.text('Library is empty'),
        findsNothing,
        reason: 'generation 0 is "not loaded yet", not an empty library',
      );
      expect(find.byType(AlbumCard), findsNothing);
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'albumsPage'),
        isEmpty,
        reason: 'the grid does not query the empty pre-load feed',
      );

      bridge.albums = _albums(2000);
      bridge.setSnapshot(testSnapshot(libraryGeneration: 1, albumCount: 2000));
      bridge.albumPageGate = Completer<void>();
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          libraryMeta: LibraryMeta(
            generation: 1,
            albumCount: 2000,
            trackCount: 2000,
            restoredFromBackup: false,
          ),
        ),
      );
      await tester.pump();

      // The first real page is in flight and `skipLoadingOnReload` keeps the old empty page:
      // it belongs to generation 0, so it is still "not loaded yet", not an empty library.
      expect(containerOf(tester).read(albumsProvider).isLoading, isTrue);
      expect(find.text('Library is empty'), findsNothing);
      expect(find.byType(AlbumCard), findsNothing);

      bridge.albumPageGate!.complete();
      await tester.pumpAndSettle();

      expect(find.byType(AlbumCard), findsWidgets);
      expect(find.text('Library is empty'), findsNothing);
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'albumsPage'),
        isNotEmpty,
      );
    },
  );

  testWidgets('an album with no year omits the year separator', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
      albums: <AlbumSummary>[
        const AlbumSummary(
          key: 'Unknown\u001FArtist',
          name: 'Unknown Year',
          artist: 'Artist',
          year: 0,
          trackCount: 1,
          durationS: 60,
        ),
      ],
    );

    expect(
      find.descendant(
        of: find.byType(AlbumCard),
        matching: find.text('Artist'),
      ),
      findsOneWidget,
    );
    expect(find.textContaining('· 0'), findsNothing);
  });

  testWidgets('an empty library after the load shows the empty state', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(libraryGeneration: 1),
    );

    expect(find.text('Library is empty'), findsOneWidget);
  });

  testWidgets(
    'a generation bump keeps a deep grid (400 rows) and its scroll offset',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        albums: _albums(400),
      );
      final container = containerOf(tester);
      for (int i = 0; i < 3; i++) {
        await container.read(albumsProvider.notifier).loadMore();
      }
      await tester.pumpAndSettle();
      expect(container.read(albumsProvider).value!.albums, hasLength(400));

      final ScrollableState scrollable = tester.state<ScrollableState>(
        find.descendant(
          of: find.byType(GridView),
          matching: find.byType(Scrollable),
        ),
      );
      scrollable.position.jumpTo(2400);
      await tester.pumpAndSettle();
      final double offset = scrollable.position.pixels;
      expect(offset, greaterThan(0));

      final int beforeReload = bridge.calls.length;
      bridge.albumPageGate = Completer<void>();
      bridge.setSnapshot(testSnapshot(libraryGeneration: 2, albumCount: 400));
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          libraryMeta: LibraryMeta(
            generation: 2,
            albumCount: 400,
            trackCount: 400,
            restoredFromBackup: false,
          ),
        ),
      );
      await tester.pump();

      expect(find.byType(AlbumCard), findsWidgets);
      expect(scrollable.position.pixels, closeTo(offset, 0.5));

      bridge.albumPageGate!.complete();
      await tester.pumpAndSettle();
      expect(container.read(albumsProvider).value!.albums, hasLength(400));
      expect(
        scrollable.position.pixels,
        closeTo(offset, 0.5),
        reason: 'the reload restored 400 rows, not just the first page',
      );
      final List<int> offsets = bridge.calls
          .skip(beforeReload)
          .where((BridgeCall call) => call.name == 'albumsPage')
          .map(
            (BridgeCall call) =>
                (call.argument! as Map<String, Object>)['offset']! as int,
          )
          .toList(growable: false);
      expect(offsets, containsAllInOrder(<int>[0, 100, 200, 300]));
    },
  );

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

    final Finder card = find.byType(AlbumCard);
    // The play button appears on hover (UX_SPEC §4.2); hover the card first.
    final TestGesture mouse = await tester.createGesture(
      kind: PointerDeviceKind.mouse,
    );
    addTearDown(mouse.removePointer);
    await mouse.addPointer(location: Offset.zero);
    await mouse.moveTo(tester.getCenter(card));
    await tester.pump();
    final Finder cardPlay = find.descendant(
      of: card,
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
            .every((AlbumCard card) => card.title.startsWith('Album')),
        isTrue,
      );
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'albumsPage'),
        isNotEmpty,
      );
    },
  );
}
