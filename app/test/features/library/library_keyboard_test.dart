/// Keyboard parity in the Library (§9.3, WP5.9): arrow traversal in the
/// album grid and the artist/track lists, Alt+Enter on album and artist
/// items, the album scope's Ctrl/Shift+Enter, and the track chords the row
/// itself does not consume (Ctrl+L/P/E).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose_ui/widgets/track_row.dart' as ui;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
// The bridge model's RepeatMode is the one meant here.
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

AlbumSummary _album(int index) => AlbumSummary(
  key: 'Album $index\u001FArtist',
  name: 'Album $index',
  artist: 'Artist',
  year: 2020,
  trackCount: 2,
  durationS: 240,
);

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
    albumCount: 1,
    trackCount: 1,
    newestAddedAt: 0,
  ),
];

const TrackRow _trackOne = TrackRow(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album 0',
  durationS: 240,
  trackNumber: 1,
  discNumber: 1,
);
const TrackRow _trackTwo = TrackRow(
  key: '/music/two.flac',
  title: 'Two',
  artist: 'Artist',
  album: 'Album 0',
  durationS: 200,
  trackNumber: 2,
  discNumber: 1,
);
const TrackRow _trackThree = TrackRow(
  key: '/music/three.flac',
  title: 'Three',
  artist: 'Second Artist',
  album: 'Album 1',
  durationS: 180,
  trackNumber: 1,
  discNumber: 1,
);

const List<TrackRow> _tracks = <TrackRow>[_trackOne, _trackTwo, _trackThree];

Future<FakeBridge> _pumpLibrary(WidgetTester tester) => pumpApp(
  tester,
  // Three grid columns: 8 albums give the grid a second and third row.
  size: const Size(700, 800),
  albums: <AlbumSummary>[for (int i = 0; i < 8; i++) _album(i)],
  artists: _artists,
  libraryTracks: _tracks,
  albumTracks: <String, List<TrackRow>>{
    _album(0).key: const <TrackRow>[_trackOne, _trackTwo],
    _album(1).key: const <TrackRow>[_trackThree],
  },
  artistTracks: <String, List<TrackRow>>{
    'artist': const <TrackRow>[_trackOne, _trackTwo],
    'second': const <TrackRow>[_trackThree],
  },
);

/// Whether [node]'s widget lives inside [item].
bool _inside(FocusNode? node, Element item) {
  final BuildContext? context = node?.context;
  if (context == null) {
    return false;
  }
  bool inside = false;
  context.visitAncestorElements((Element ancestor) {
    if (ancestor == item) {
      inside = true;
      return false;
    }
    return true;
  });
  return inside;
}

/// The topmost focus node the item itself owns (its row/card node, not a
/// child menu or play button that appears when the item is focused).
FocusNode _nodeIn(WidgetTester tester, Finder item) {
  final Element itemElement = tester.element(item);
  for (final FocusNode node
      in FocusManager.instance.rootScope.traversalDescendants) {
    if (_inside(node, itemElement) && !_inside(node.parent, itemElement)) {
      return node;
    }
  }
  throw StateError('no focus node inside $item');
}

Future<void> _focus(WidgetTester tester, Finder item) async {
  _nodeIn(tester, item).requestFocus();
  await tester.pump();
}

int _focusedIndex(WidgetTester tester, Finder items) {
  final int count = items.evaluate().length;
  for (int i = 0; i < count; i++) {
    final Element itemElement = tester.element(items.at(i));
    final bool focused = FocusManager.instance.rootScope.traversalDescendants
        .any((FocusNode node) => node.hasFocus && _inside(node, itemElement));
    if (focused) {
      return i;
    }
  }
  return -1;
}

Future<void> _press(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool control = false,
  bool shift = false,
  bool alt = false,
}) async {
  if (control) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  }
  if (shift) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (alt) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
  }
  await tester.sendKeyEvent(key);
  if (alt) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  }
  if (shift) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (control) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  }
  await tester.pumpAndSettle();
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

void main() {
  testWidgets('the album grid traverses in two dimensions', (
    WidgetTester tester,
  ) async {
    await _pumpLibrary(tester);
    final Finder cards = find.byType(AlbumCard);
    expect(cards, findsAtLeastNWidgets(6));

    await _focus(tester, cards.at(0));
    expect(_focusedIndex(tester, cards), 0);

    await _press(tester, LogicalKeyboardKey.arrowRight);
    expect(_focusedIndex(tester, cards), 1, reason: '→ moves one card');

    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      _focusedIndex(tester, cards),
      4,
      reason: '↓ moves one grid row (three columns at 700 dp)',
    );

    await _press(tester, LogicalKeyboardKey.arrowLeft);
    expect(_focusedIndex(tester, cards), 3, reason: '← moves one card');

    await _press(tester, LogicalKeyboardKey.arrowUp);
    expect(_focusedIndex(tester, cards), 0, reason: '↑ moves one grid row');
  });

  testWidgets('album cards answer Alt+Enter and the album scope chords', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    final Finder cards = find.byType(AlbumCard);

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.enter, control: true);
    expect(
      _calls(bridge, 'insertPlayNextAlbum').single.argument,
      _album(0).key,
    );

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.enter, shift: true);
    expect(_calls(bridge, 'addAlbumToQueue').single.argument, _album(0).key);

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.delete, shift: true);
    expect(find.byType(AlertDialog), findsOneWidget);
    await tester.tap(find.widgetWithText(TextButton, 'Remove'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'deleteAlbums'), hasLength(1));

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.enter, alt: true);
    expect(find.byType(AlbumDetailPage), findsOneWidget);
    expect(
      tester.widget<AlbumDetailPage>(find.byType(AlbumDetailPage)).albumKey,
      _album(0).key,
    );
  });

  testWidgets('the artist grid traverses in 2D and opens with Alt+Enter', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(700, 800),
      artists: const <ArtistSummary>[
        ArtistSummary(
          key: 'a0',
          name: 'Artist 0',
          albumCount: 1,
          trackCount: 1,
          newestAddedAt: 0,
        ),
        ArtistSummary(
          key: 'a1',
          name: 'Artist 1',
          albumCount: 1,
          trackCount: 1,
          newestAddedAt: 0,
        ),
        ArtistSummary(
          key: 'a2',
          name: 'Artist 2',
          albumCount: 1,
          trackCount: 1,
          newestAddedAt: 0,
        ),
        ArtistSummary(
          key: 'a3',
          name: 'Artist 3',
          albumCount: 1,
          trackCount: 1,
          newestAddedAt: 0,
        ),
        ArtistSummary(
          key: 'a4',
          name: 'Artist 4',
          albumCount: 1,
          trackCount: 1,
          newestAddedAt: 0,
        ),
      ],
    );
    await tester.ensureVisible(find.text('Artists'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Artists'));
    await tester.pumpAndSettle();

    final Finder cards = find.descendant(
      of: find.byType(ArtistListSection),
      matching: find.byType(AlbumCard),
    );
    expect(cards, findsNWidgets(5));

    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.arrowRight);
    expect(_focusedIndex(tester, cards), 1, reason: '→ moves one card');

    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      _focusedIndex(tester, cards),
      4,
      reason: '↓ moves one grid row (three columns at 700 dp)',
    );

    await _press(tester, LogicalKeyboardKey.arrowLeft);
    expect(_focusedIndex(tester, cards), 3, reason: '← moves one card');

    await _press(tester, LogicalKeyboardKey.arrowUp);
    expect(_focusedIndex(tester, cards), 0, reason: '↑ moves one grid row');

    await _press(tester, LogicalKeyboardKey.arrowRight);
    await _press(tester, LogicalKeyboardKey.enter, alt: true);
    expect(find.byType(ArtistDetailPage), findsOneWidget);
    expect(
      tester.widget<ArtistDetailPage>(find.byType(ArtistDetailPage)).artistKey,
      'a1',
    );
  });

  testWidgets('track rows traverse and keep Enter, Ctrl+L and Ctrl+P', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();

    final Finder rows = find.byType(ui.TrackRow);
    expect(rows, findsNWidgets(3));

    await _focus(tester, rows.at(0));
    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(_focusedIndex(tester, rows), 1, reason: '↓ moves to the next row');

    await _press(tester, LogicalKeyboardKey.enter);
    expect(_calls(bridge, 'playScope'), hasLength(1));

    await _focus(tester, rows.at(0));
    await _press(tester, LogicalKeyboardKey.keyL, control: true);
    expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
      '/music/one.flac',
    ]);

    await _press(tester, LogicalKeyboardKey.keyP, control: true);
    expect(find.byType(AddToPlaylistPicker), findsOneWidget);
    await _press(tester, LogicalKeyboardKey.escape);
    expect(find.byType(AddToPlaylistPicker), findsNothing);

    await _focus(tester, rows.at(0));
    await _press(tester, LogicalKeyboardKey.keyE, control: true);
    expect(find.byType(TagEditorDialog), findsOneWidget);
  });

  testWidgets('Ctrl+L and Ctrl+E act on a multi-selection, not one row', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();
    final Finder rows = find.byType(ui.TrackRow);

    await tester.tap(rows.at(0));
    await tester.pumpAndSettle();
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.tap(rows.at(1));
    await tester.pumpAndSettle();
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    expect(find.text('2 selected'), findsOneWidget);

    await _focus(tester, rows.at(1));
    await _press(tester, LogicalKeyboardKey.keyL, control: true);
    // The Tracks tab sorts by name: One, Three, Two.
    expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
      '/music/one.flac',
      '/music/three.flac',
    ]);

    await _press(tester, LogicalKeyboardKey.keyE, control: true);
    expect(
      tester.widget<TagEditorDialog>(find.byType(TagEditorDialog)).paths,
      <String>['/music/one.flac', '/music/three.flac'],
    );
  });

  testWidgets('catalogue chords stay out of an open item menu', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpLibrary(tester);
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();
    final Finder rows = find.byType(ui.TrackRow);

    await _focus(tester, rows.at(0));
    await _press(tester, LogicalKeyboardKey.contextMenu);
    await _press(tester, LogicalKeyboardKey.keyL, control: true);
    expect(
      _calls(bridge, 'toggleLikeTracks'),
      isEmpty,
      reason: 'an open MenuAnchor keeps Ctrl+L',
    );

    await _press(tester, LogicalKeyboardKey.escape);
    await tester.tap(find.text('Albums'));
    await tester.pumpAndSettle();
    final Finder cards = find.byType(AlbumCard);
    await _focus(tester, cards.at(0));
    await _press(tester, LogicalKeyboardKey.contextMenu);
    await _press(tester, LogicalKeyboardKey.delete, shift: true);
    expect(
      find.byType(AlertDialog),
      findsNothing,
      reason: 'an open MenuAnchor keeps Shift+Delete',
    );
  });
}
