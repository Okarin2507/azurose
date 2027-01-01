/// Library tabs (WP5.2): Artists list-detail, Tracks rows and quality,
/// filter/chips/sort queries, key-based Play/Shuffle, desktop multi-select,
/// and the scan banner.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/application/albums_controller.dart';
import 'package:azurose/features/library/presentation/sections/tracks_section.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/library/presentation/widgets/selection_bar.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const List<ArtistSummary> _artists = <ArtistSummary>[
  ArtistSummary(
    key: 'artist',
    name: 'Artist',
    albumCount: 1,
    trackCount: 2,
    newestAddedAt: 0,
  ),
  ArtistSummary(
    key: 'second',
    name: 'Second Artist',
    albumCount: 2,
    trackCount: 5,
    newestAddedAt: 0,
  ),
];

const TrackRow _trackOne = TrackRow(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 24,
  sampleRate: 96000,
);
const TrackRow _trackTwo = TrackRow(
  key: '/music/two.flac',
  title: 'Two',
  artist: 'Artist',
  album: 'Album',
  durationS: 200,
  trackNumber: 2,
  discNumber: 1,
  codec: 'MP3',
  sampleRate: 44100,
);
const TrackRow _trackThree = TrackRow(
  key: '/music/three.flac',
  title: 'Three',
  artist: 'Second Artist',
  album: 'Other',
  durationS: 180,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 16,
  sampleRate: 44100,
);

const List<AlbumSummary> _albums = <AlbumSummary>[
  AlbumSummary(
    key: 'Album\u001FArtist',
    name: 'Album',
    artist: 'Artist',
    year: 2020,
    trackCount: 2,
    durationS: 440,
  ),
  AlbumSummary(
    key: 'Other\u001FSecond Artist',
    name: 'Other',
    artist: 'Second Artist',
    year: 2021,
    trackCount: 1,
    durationS: 180,
  ),
];

Future<FakeBridge> _pumpLibrary(WidgetTester tester) => pumpApp(
  tester,
  size: const Size(1000, 800),
  albums: _albums,
  artists: _artists,
  libraryTracks: const <TrackRow>[_trackOne, _trackTwo, _trackThree],
  albumTracks: <String, List<TrackRow>>{
    testAlbum.key: const <TrackRow>[_trackOne, _trackTwo],
  },
  artistTracks: <String, List<TrackRow>>{
    'artist': const <TrackRow>[_trackOne, _trackTwo],
  },
);

BridgeCall _call(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).single;

void main() {
  testWidgets('the Artists tab shows the iced-style artist card grid', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester);

    await tester.tap(find.text('Artists'));
    await tester.pumpAndSettle();

    expect(find.text('Second Artist'), findsWidgets);
    expect(
      find.descendant(
        of: find.byType(ArtistListSection),
        matching: find.byType(GridView),
      ),
      findsOneWidget,
    );
    expect(find.text('2 albums · 5 tracks'), findsOneWidget);

    // Tapping an artist card opens its detail page.
    await tester.tap(find.text('Artist').first);
    await tester.pumpAndSettle();
    expect(find.text('Most played'), findsOneWidget);
  });

  testWidgets('the Tracks tab shows quality and plays from a double tap', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);

    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();

    expect(find.byType(TracksSection), findsOneWidget);
    expect(find.textContaining('FLAC 24/96'), findsOneWidget);
    expect(find.textContaining('FLAC 16/44.1'), findsOneWidget);
    expect(find.textContaining('MP3'), findsOneWidget);
    expect(
      find.textContaining('MP3 44'),
      findsNothing,
      reason: 'a lossy file shows its codec only, never its sample rate',
    );

    // Single tap selects only; the second quick tap plays from that row in
    // the shown (name-sorted) scope.
    await tester.tap(find.text('Two'));
    await tester.pump();
    expect(find.text('1 selected'), findsOneWidget);
    await tester.tap(find.text('Two'));
    await tester.pumpAndSettle();

    final BridgeCall play = _call(bridge, 'playScope');
    final Map<String, Object?> argument =
        play.argument! as Map<String, Object?>;
    final TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.all);
    expect(argument['start'], 2, reason: 'name order: One, Three, Two');
    expect(argument['sort'], LibrarySort.nameAsc);
  });

  testWidgets('a Tracks row plays from Enter in the shown scope', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('One'));
    await tester.pumpAndSettle();
    Focus.of(tester.element(find.text('One'))).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();

    final BridgeCall play = _call(bridge, 'playScope');
    final Map<String, Object?> argument =
        play.argument! as Map<String, Object?>;
    expect(argument['start'], 0);
  });

  testWidgets('filter text and chips query the engine; no matches clears', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);

    containerOf(tester)
        .read(albumsProvider.notifier)
        .setQuery(filter: const AlbumFilter(text: 'zzz-no-match'));
    await tester.pumpAndSettle();

    expect(find.text('No albums match these filters'), findsOneWidget);
    expect(find.text('Clear filters'), findsOneWidget);
    expect(find.widgetWithText(FilledButton, 'Shuffle'), findsOneWidget);
    final List<BridgeCall> albumCalls = bridge.calls
        .where((BridgeCall call) => call.name == 'albumsPage')
        .toList(growable: false);
    final Map<String, Object> lastArgument =
        albumCalls.last.argument! as Map<String, Object>;
    expect((lastArgument['filter']! as AlbumFilter).text, 'zzz-no-match');

    await tester.tap(find.text('Clear filters'));
    await tester.pumpAndSettle();
    expect(find.text('No albums match these filters'), findsNothing);
    expect(find.text('Album'), findsWidgets);
  });

  testWidgets('Albums Shuffle sends the shown scope, never track keys', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);

    expect(find.widgetWithText(FilledButton, 'Play'), findsNothing);
    await tester.tap(find.widgetWithText(FilledButton, 'Shuffle'));
    await tester.pumpAndSettle();
    final BridgeCall play = _call(bridge, 'playScope');
    final Map<String, Object?> argument =
        play.argument! as Map<String, Object?>;
    final TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.albums);
    expect(scope.sort, LibrarySort.addedDesc);
    expect(argument['shuffle'], isTrue);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'playTracks'),
      isEmpty,
      reason: 'no track-key list crosses to the bridge for Shuffle',
    );
  });

  testWidgets(
    'long-press selects an album; the bar plays the albumKeys scope',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _pumpLibrary(tester);

      await tester.longPress(find.text('Album'));
      await tester.pumpAndSettle();

      expect(find.text('1 selected'), findsOneWidget);
      await tester.tap(find.widgetWithText(FilledButton, 'Play'));
      await tester.pumpAndSettle();

      final BridgeCall play = _call(bridge, 'playScope');
      final Map<String, Object?> argument =
          play.argument! as Map<String, Object?>;
      final TrackScope scope = argument['scope']! as TrackScope;
      expect(scope.kind, TrackScopeKind.albumKeys);
      expect(scope.keys, <String>['Album\u001FArtist']);
    },
  );

  testWidgets('Shift+click selects a range of tracks', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('One'));
    await tester.pumpAndSettle();
    expect(find.text('1 selected'), findsOneWidget);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pump();
    await tester.tap(find.text('Two'), warnIfMissed: false);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();

    expect(find.text('3 selected'), findsOneWidget);
  });

  testWidgets('the scan banner shows progress and cancels the scan', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        scanProgress: ScanProgress(phase: 'scanning', scanned: 4, total: 9),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Reading tags · 4 of 9'), findsOneWidget);
    await tester.tap(find.text('Cancel scan'));
    await tester.pumpAndSettle();
    expect(_call(bridge, 'cancelScan'), isNotNull);
  });

  testWidgets('the scan banner reports a finished scan, then hides', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        scanProgress: ScanProgress(phase: 'tags', scanned: 9, total: 9),
      ),
    );
    await tester.pump();
    bridge.emit(const ProjectionEvent(seq: 3, scanFinishedCancelled: false));
    await tester.pumpAndSettle();

    // testSnapshot reports 0 tracks; the line still names the finished state.
    expect(find.textContaining('Library up to date'), findsOneWidget);
    await tester.pump(const Duration(seconds: 6));
    await tester.pumpAndSettle();
    expect(find.textContaining('Library up to date'), findsNothing);
  });

  testWidgets('the albums error copies the formatted bridge detail', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);

    // The next albums reload fails with a real generated BridgeError.
    bridge.albumsPageError = const rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.libraryUnavailable,
      message: 'library.json is unreadable',
    );
    bridge.setSnapshot(testSnapshot(libraryGeneration: 2));
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 2,
          albumCount: 3,
          trackCount: 3,
          restoredFromBackup: false,
          folderCount: 1,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text("Can't read your library"), findsOneWidget);
    expect(find.text('Copy details'), findsOneWidget);

    String? copied;
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (MethodCall call) async {
        if (call.method == 'Clipboard.setData') {
          copied = (call.arguments as Map<Object?, Object?>)['text'] as String?;
        }
        return null;
      },
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        null,
      ),
    );
    await tester.tap(find.text('Copy details'));
    await tester.pumpAndSettle();
    expect(
      copied,
      'libraryUnavailable: library.json is unreadable\n'
      '/tmp/azurose-test/library.json',
    );
  });

  testWidgets('Ctrl+A in the top search field selects text, not albums', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester);
    final Finder searchField = find.byType(TextField).first;
    await tester.tap(searchField);
    await tester.pump();

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyA);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(
      find.text('2 selected'),
      findsNothing,
      reason: 'Ctrl+A belongs to the text field while it is focused',
    );

    // Back on Library outside a text field, Ctrl+A selects every shown album.
    await tester.tap(find.text('Albums'));
    await tester.pumpAndSettle();
    Focus.of(tester.element(find.text('Album').first)).requestFocus();
    await tester.pump();
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyA);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(find.text('2 selected'), findsOneWidget);
  });

  testWidgets('Esc clears a selection, then bubbles to close the pane', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('One'));
    await tester.pumpAndSettle();
    expect(find.text('1 selected'), findsOneWidget);
    Focus.of(tester.element(find.text('One'))).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(find.text('1 selected'), findsNothing);

    // With nothing selected, Esc is not swallowed by the list: it reaches
    // the shell and closes the supporting pane.
    final ProviderContainer container = containerOf(tester);
    container
        .read(supportingPaneProvider.notifier)
        .toggle(SupportingPaneTab.upNext);
    await tester.pumpAndSettle();
    expect(container.read(supportingPaneProvider).isOpen, isTrue);

    Focus.of(tester.element(find.text('One'))).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(
      container.read(supportingPaneProvider).isOpen,
      isFalse,
      reason: 'Esc with no selection closes the pane instead of clearing',
    );
  });

  testWidgets('an expired scan banner does not reappear on return', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        scanProgress: ScanProgress(phase: 'tags', scanned: 9, total: 9),
      ),
    );
    await tester.pump();
    bridge.emit(const ProjectionEvent(seq: 3, scanFinishedCancelled: false));
    await tester.pumpAndSettle();
    expect(find.textContaining('Library up to date'), findsOneWidget);

    // Leave Library; the store's five-second expiry fires while away.
    containerOf(tester).read(routerProvider).go('/settings');
    await tester.pumpAndSettle();
    await tester.pump(const Duration(seconds: 6));
    containerOf(tester).read(routerProvider).go('/library');
    await tester.pumpAndSettle();
    expect(
      find.textContaining('Library up to date'),
      findsNothing,
      reason: 'returning to Library must not resurrect the expired banner',
    );
  });

  testWidgets('artist master rows carry the catalogue menu and Enter plays', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    await tester.tap(find.text('Artists'));
    await tester.pumpAndSettle();

    // The card's context menu is the Artist catalogue for that artist.
    final Finder firstArtistCard = find
        .descendant(
          of: find.descendant(
            of: find.byType(ArtistListSection),
            matching: find.byType(AlbumCard),
          ),
          matching: find.byType(InkWell),
        )
        .first;
    tester.widget<InkWell>(firstArtistCard).focusNode!.requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.contextMenu);
    await tester.pumpAndSettle();
    expect(find.text('Play next'), findsWidgets);
    await tester.tap(find.text('Play next').first);
    await tester.pumpAndSettle();
    BridgeCall next = _call(bridge, 'playNextScope');
    Map<String, Object?> argument = next.argument! as Map<String, Object?>;
    TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.artist);
    expect(scope.key, 'artist');

    // Enter on a focused master row plays that artist (natural order).
    bridge.calls.clear();
    Focus.of(tester.element(find.text('Second Artist').first)).requestFocus();
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    final BridgeCall play = _call(bridge, 'playScope');
    argument = play.argument! as Map<String, Object?>;
    scope = argument['scope']! as TrackScope;
    expect(scope.key, 'second');
    expect(argument['sort'], isNull);
  });

  group('Tracks additions (WP5.15b)', () {
    testWidgets('Tracks toolbar keeps Play and omits the Shuffle button', (
      WidgetTester tester,
    ) async {
      await _pumpLibrary(tester);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();

      expect(find.widgetWithText(FilledButton, 'Play'), findsOneWidget);
      expect(find.widgetWithText(FilledButton, 'Shuffle'), findsNothing);
      expect(find.byIcon(AzuroseIcons.shuffle), findsNothing);
    });

    testWidgets(
      'hovering a Tracks row keeps only the ⋮ menu and opens Add to playlist',
      (WidgetTester tester) async {
        await _pumpLibrary(tester);
        await tester.tap(find.text('Tracks'));
        await tester.pumpAndSettle();

        final TestGesture mouse = await tester.createGesture(
          kind: PointerDeviceKind.mouse,
        );
        await mouse.addPointer(location: Offset.zero);
        addTearDown(mouse.removePointer);
        await mouse.moveTo(tester.getCenter(find.text('One')));
        await tester.pumpAndSettle();

        // No extra inline hover buttons — only the ⋮ menu button.
        expect(find.byIcon(AzuroseIcons.playlistPlay), findsNothing);
        await tester.tap(find.byTooltip('More options').first);
        await tester.pumpAndSettle();

        await tester.tap(find.text('Add to playlist…'));
        await tester.pumpAndSettle();

        expect(find.byType(AddToPlaylistPicker), findsOneWidget);
        expect(
          tester
              .widget<AddToPlaylistPicker>(find.byType(AddToPlaylistPicker))
              .trackKeys,
          <String>['/music/one.flac'],
          reason: 'T3b: the row menu targets that track',
        );
      },
    );

    testWidgets('the selection bar reaches Add to playlist in one more step', (
      WidgetTester tester,
    ) async {
      await _pumpLibrary(tester);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();

      // Pointer multi-select: click, then Shift+click (T3c).
      await tester.tap(find.text('One'));
      await tester.pumpAndSettle();
      await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
      await tester.pump();
      await tester.tap(find.text('Two'), warnIfMissed: false);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
      await tester.pumpAndSettle();
      expect(find.text('3 selected'), findsOneWidget);

      final Finder addToPlaylist = find.widgetWithText(
        FilledButton,
        'Add to playlist…',
      );
      expect(addToPlaylist, findsOneWidget);
      await tester.tap(addToPlaylist);
      await tester.pumpAndSettle();

      final AddToPlaylistPicker picker = tester.widget<AddToPlaylistPicker>(
        find.byType(AddToPlaylistPicker),
      );
      expect(picker.trackKeys, hasLength(3));
    });

    testWidgets('the selection menu lists favorites, playlist and tags', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpLibrary(tester);
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();

      await tester.tap(find.text('One'));
      await tester.pumpAndSettle();

      await tester.tap(
        find.descendant(
          of: find.byType(SelectionBar),
          matching: find.byIcon(AzuroseIcons.moreVert),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Add to favorites'), findsWidgets);
      expect(find.text('Add to playlist…'), findsWidgets);
      expect(find.text('Edit tags…'), findsWidgets);

      await tester.tap(find.text('Add to favorites').last);
      await tester.pumpAndSettle();
      expect(_call(bridge, 'toggleLikeTracks').argument, <String>[
        '/music/one.flac',
      ]);
    });
  });
}
