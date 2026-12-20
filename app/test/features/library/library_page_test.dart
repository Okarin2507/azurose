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

  testWidgets('the 1920 px album grid uses iced-like 7-column proportions', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1920, 1080),
      snapshot: testSnapshot(libraryGeneration: 1, albumCount: 14),
      albums: _albums(14),
    );

    final List<AlbumCard> cards = tester
        .widgetList<AlbumCard>(find.byType(AlbumCard))
        .toList(growable: false);
    expect(cards.length, greaterThanOrEqualTo(7));
    final double firstTop = tester.getTopLeft(find.byType(AlbumCard).first).dy;
    final int firstRow = <int>[
      for (int i = 0; i < cards.length; i++)
        if ((tester.getTopLeft(find.byType(AlbumCard).at(i)).dy - firstTop)
                .abs() <
            1)
          i,
    ].length;
    expect(firstRow, 7, reason: '7 columns at the 1920×1080 reference width');
    final double gridWidth = tester.getSize(find.byType(GridView)).width;
    final Size cardSize = tester.getSize(find.byType(AlbumCard).first);
    expect(
      cardSize.width,
      closeTo((gridWidth - 24 * 2 - 12 * 6) / 7, 1.5),
      reason: '24 dp side padding and 12 dp gaps around 7 cards',
    );
    expect(
      cardSize.height,
      closeTo(cardSize.width + 70, 1.5),
      reason: 'square cover plus the iced 1.0.0 70 dp text block',
    );
  });

  testWidgets('the compact album grid stays a two-column grid', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(400, 800),
      snapshot: testSnapshot(libraryGeneration: 1, albumCount: 4),
      albums: _albums(4),
    );

    final double gridWidth = tester.getSize(find.byType(GridView)).width;
    final Size cardSize = tester.getSize(find.byType(AlbumCard).first);
    expect(
      cardSize.width,
      closeTo((gridWidth - 16 * 2 - 12) / 2, 1.0),
      reason: '16 dp side padding and two columns on compact',
    );
  });

  testWidgets('compact album cards show Compose 1.0.1 title, artist and meta', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(390, 800),
      snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
      albums: _albums(1),
    );
    final AlbumCard card = tester.widget<AlbumCard>(find.byType(AlbumCard));
    expect(card.titleMaxLines, 2);
    expect(card.subtitle, 'Artist');
    expect(card.meta, '2020 \u00b7 1 track');
    expect(card.quality, isNull);
    expect(find.text('2020 \u00b7 1 track'), findsOneWidget);
  });

  testWidgets('wide album cards keep the clean 2-line iced 1.0.0 caption', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(libraryGeneration: 1, albumCount: 1),
      albums: _albums(1),
    );
    final AlbumCard card = tester.widget<AlbumCard>(find.byType(AlbumCard));
    expect(card.titleMaxLines, 1);
    expect(card.subtitle, 'Artist \u00b7 2020');
    expect(card.meta, isNull);
    expect(card.quality, isNull);
  });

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
