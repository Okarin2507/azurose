/// Artist detail (S4): header, picture (query + live event), Play/Shuffle
/// over the artist scope, most-played rows, albums, and the not-found state.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/artist_detail_section.dart';
import 'package:azurose/features/library/presentation/widgets/artist_track_row.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const List<TrackRow> _artistTracks = <TrackRow>[
  TrackRow(
    key: '/music/one.flac',
    title: 'One',
    artist: 'Artist',
    album: 'Album',
    durationS: 240,
    trackNumber: 1,
    discNumber: 1,
  ),
  TrackRow(
    key: '/music/two.flac',
    title: 'Two',
    artist: 'Artist',
    album: 'Album',
    durationS: 200,
    trackNumber: 2,
    discNumber: 1,
  ),
];

Future<FakeBridge> _pumpArtist(
  WidgetTester tester, {
  String key = 'artist',
}) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: const Size(1000, 800),
    albums: const <AlbumSummary>[testAlbum],
    artists: const <ArtistSummary>[
      ArtistSummary(
        key: 'artist',
        name: 'Artist',
        albumCount: 1,
        trackCount: 2,
        newestAddedAt: 0,
      ),
    ],
    albumTracks: <String, List<TrackRow>>{testAlbum.key: _artistTracks},
    artistTracks: <String, List<TrackRow>>{'artist': _artistTracks},
  );
  containerOf(tester).read(routerProvider).go(LibraryRoutes.artist(key));
  await tester.pumpAndSettle();
  return bridge;
}

BridgeCall _call(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).single;

/// The topmost focus node inside [item] (the item's own row/card node).
FocusNode _nodeIn(WidgetTester tester, Finder item) {
  final Element itemElement = tester.element(item);
  bool inside(FocusNode? node) {
    final BuildContext? context = node?.context;
    if (context == null) {
      return false;
    }
    bool found = false;
    context.visitAncestorElements((Element ancestor) {
      if (ancestor == itemElement) {
        found = true;
        return false;
      }
      return true;
    });
    return found;
  }

  for (final FocusNode node
      in FocusManager.instance.rootScope.traversalDescendants) {
    if (inside(node) && !inside(node.parent)) {
      return node;
    }
  }
  throw StateError('no focus node inside $item');
}

Future<void> _focus(WidgetTester tester, Finder item) async {
  _nodeIn(tester, item).requestFocus();
  await tester.pump();
}

Future<void> _press(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool control = false,
  bool shift = false,
}) async {
  if (control) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  }
  if (shift) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  }
  await tester.sendKeyEvent(key);
  if (shift) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (control) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  }
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('the artist page shows header, most played and albums', (
    WidgetTester tester,
  ) async {
    await _pumpArtist(tester);

    expect(find.byType(ArtistDetailPage), findsOneWidget);
    expect(find.text('1 album · 2 tracks'), findsOneWidget);
    expect(find.text('Most played'), findsOneWidget);
    expect(
      find.widgetWithText(OutlinedButton, 'Change picture…'),
      findsOneWidget,
    );
    expect(find.text('One'), findsWidgets);
    expect(find.text('Two'), findsWidgets);
    expect(find.text('Album'), findsWidgets);
  });

  testWidgets('Play and Shuffle use the artist scope in natural order', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpArtist(tester);

    await tester.tap(find.widgetWithText(FilledButton, 'Shuffle'));
    await tester.pumpAndSettle();
    BridgeCall play = _call(bridge, 'playScope');
    Map<String, Object?> argument = play.argument! as Map<String, Object?>;
    TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.artist);
    expect(scope.key, 'artist');
    expect(argument['sort'], isNull, reason: 'natural order (sort: null)');
    expect(argument['shuffle'], isTrue);

    bridge.calls.clear();
    await tester.tap(find.byTooltip('More options').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Play').last);
    await tester.pumpAndSettle();
    play = _call(bridge, 'playScope');
    argument = play.argument! as Map<String, Object?>;
    expect(argument['sort'], isNull, reason: 'natural order (sort: null)');
    expect(argument['shuffle'], isNull);
  });

  testWidgets('the header picture follows the query, then the live event', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: const <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{testAlbum.key: _artistTracks},
      artistTracks: <String, List<TrackRow>>{'artist': _artistTracks},
    );
    bridge.artistPictureResult = const ArtistPicture(
      artistKey: 'artist',
      path: '/music/queried.png',
      custom: false,
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.artist('artist'));
    await tester.pumpAndSettle();

    String? headerPicturePath() => tester
        .widgetList<CoverImage>(find.byType(CoverImage))
        .map((CoverImage image) => image.path)
        .firstWhere(
          (String? path) =>
              path == '/music/queried.png' || path == '/music/live.png',
          orElse: () => null,
        );
    expect(headerPicturePath(), '/music/queried.png');

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        artistPictureChanged: ArtistPictureChanged(
          artistKey: 'artist',
          path: '/music/live.png',
          custom: true,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(headerPicturePath(), '/music/live.png');
  });

  testWidgets('refresh and reset picture send their bridge calls', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpArtist(tester);

    await tester.tap(find.byTooltip('Refresh picture'));
    await tester.pumpAndSettle();
    expect(_call(bridge, 'refreshArtistPicture').argument, 'artist');

    await tester.tap(find.byIcon(AzuroseIcons.moreVert).first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Reset picture'));
    await tester.pumpAndSettle();
    expect(_call(bridge, 'resetArtistPicture').argument, 'artist');
  });

  testWidgets('an unknown artist shows the not-found state', (
    WidgetTester tester,
  ) async {
    await _pumpArtist(tester, key: 'nobody');

    expect(
      find.text('This artist is not in your library any more'),
      findsOneWidget,
    );
  });

  testWidgets('retry while expanded refreshes the expanded track list', (
    WidgetTester tester,
  ) async {
    final List<TrackRow> six = List<TrackRow>.generate(
      6,
      (int i) => TrackRow(
        key: '/music/six-$i.flac',
        title: 'Six $i',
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
      albums: const <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{testAlbum.key: six},
      artistTracks: <String, List<TrackRow>>{'artist': six},
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.artist('artist'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Show all'));
    await tester.pumpAndSettle();
    expect(find.text('Six 5'), findsOneWidget);

    // The next library reload fails its track page; the error replaces the
    // expanded list. A real generated BridgeError, as the frb layer throws.
    bridge.tracksPageError = const rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.libraryUnavailable,
      message: 'library.json is unreadable',
    );
    bridge.setSnapshot(testSnapshot(libraryGeneration: 2));
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 2,
          albumCount: 1,
          trackCount: 6,
          restoredFromBackup: false,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text("Can't read your library"), findsOneWidget);
    // §8.2 rule 2: the second sentence says what to do, and the technical
    // detail sits behind Copy details instead of in the message.
    expect(
      find.text('Try again. Restart Azurose if this keeps happening.'),
      findsOneWidget,
    );
    expect(find.text('Copy details'), findsOneWidget);
    // The clipboard gets the formatted code + message + library path, never
    // "Instance of 'BridgeError'" (WP5.13 review).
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

    // Retry (with the failure cleared) must reload the expanded provider,
    // not the collapsed top-five one still on screen behind the error.
    bridge.tracksPageError = null;
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.text('Six 5'), findsOneWidget);
    final List<BridgeCall> trackCalls = bridge.calls
        .where((BridgeCall call) => call.name == 'tracksPage')
        .toList(growable: false);
    final Map<String, Object> lastArgument =
        trackCalls.last.argument! as Map<String, Object>;
    expect(lastArgument['limit'], 100, reason: 'the expanded page size');
  });

  testWidgets('most-played rows answer Ctrl+L, Ctrl+P and Ctrl+E', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpArtist(tester);
    expect(find.byType(ArtistTrackRow), findsNWidgets(2));
    final Finder rows = find.byType(ui.TrackRow);
    expect(rows, findsNWidgets(2));

    await _focus(tester, rows.at(0));
    await _press(tester, LogicalKeyboardKey.keyL, control: true);
    expect(_call(bridge, 'toggleLikeTracks').argument, <String>[
      '/music/one.flac',
    ]);

    await _press(tester, LogicalKeyboardKey.keyP, control: true);
    expect(find.byType(AddToPlaylistPicker), findsOneWidget);
    await _press(tester, LogicalKeyboardKey.escape);

    await _focus(tester, rows.at(0));
    await _press(tester, LogicalKeyboardKey.keyE, control: true);
    expect(find.byType(TagEditorDialog), findsOneWidget);
  });

  testWidgets('artist album cards answer Ctrl/Shift+Enter and Shift+Delete', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpArtist(tester);
    final Finder cards = find.descendant(
      of: find.byType(ArtistDetailSection),
      matching: find.byType(AlbumCard),
    );
    expect(cards, findsOneWidget);

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.enter, control: true);
    expect(_call(bridge, 'insertPlayNextAlbum').argument, testAlbum.key);

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.enter, shift: true);
    expect(_call(bridge, 'addAlbumToQueue').argument, testAlbum.key);

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.delete, shift: true);
    expect(find.byType(AlertDialog), findsOneWidget);
    await tester.tap(find.widgetWithText(TextButton, 'Remove'));
    await tester.pumpAndSettle();
    expect(_call(bridge, 'deleteAlbums').argument, isNotEmpty);
  });
}
