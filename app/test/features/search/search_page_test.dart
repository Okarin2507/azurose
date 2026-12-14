/// The Search destination (WP5.12, UX_SPEC §4.5, §8.1 S8, §9.3): grouped
/// type-ahead results on compact and wide windows, the field keys (↓ into
/// the results, Enter / Shift+Enter / Ctrl+Enter, Esc), the row traversal,
/// the type chips, Show-all expansion, the no-hits and error states, and
/// the recent searches.
library;

import 'dart:async';

import 'package:azurose/app/router.dart';
import 'package:azurose/core/platform/capabilities.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/search/application/search_controller.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:azurose/features/search/presentation/widgets/search_album_tile.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
// Hide the animation RepeatMode enum; the bridge model's is meant here.
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const Size _compact = Size(400, 800);
const Size _wide = Size(1000, 800);

TrackRow _track(String title, {String artistKey = 'aster'}) => TrackRow(
  key: '/music/$title.flac',
  title: title,
  artist: 'Aster',
  album: 'Bloom',
  durationS: 200,
  trackNumber: 1,
  discNumber: 1,
  codec: 'FLAC',
  bitsPerSample: 16,
  sampleRate: 44100,
  artistKey: artistKey,
);

const AlbumSummary _album = AlbumSummary(
  key: 'Bloom\u001FAster',
  name: 'Bloom',
  artist: 'Aster',
  year: 2024,
  trackCount: 2,
  durationS: 400,
  artistKey: 'aster',
);

const ArtistSummary _artist = ArtistSummary(
  key: 'aster',
  name: 'Aster',
  albumCount: 1,
  trackCount: 2,
  newestAddedAt: 0,
);

const PlaylistHit _playlist = PlaylistHit(
  id: 7,
  name: 'Aster Mix',
  smart: false,
  trackCount: 3,
);

Future<FakeBridge> _pumpSearch(
  WidgetTester tester, {
  required Size size,
  List<TrackRow>? tracks,
  List<AlbumSummary>? albums,
  List<ArtistSummary>? artists,
}) async {
  final FakeBridge bridge = await pumpApp(
    tester,
    size: size,
    albums: albums ?? const <AlbumSummary>[_album],
    artists: artists ?? const <ArtistSummary>[_artist],
    libraryTracks:
        tracks ?? <TrackRow>[_track('Aster One'), _track('Aster Two')],
    searchPlaylists: const <PlaylistHit>[_playlist],
  );
  containerOf(tester).read(routerProvider).go(SearchRoutes.search);
  await tester.pumpAndSettle();
  return bridge;
}

/// Types [text] into the (single) search field and lets the debounce fire.
Future<void> _type(WidgetTester tester, String text) async {
  await tester.enterText(find.byType(SearchBar).first, text);
  await tester.pump(const Duration(milliseconds: 250));
  await tester.pumpAndSettle();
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

bool _fieldHasFocus() {
  final BuildContext? context = FocusManager.instance.primaryFocus?.context;
  return context?.widget is EditableText ||
      (context != null && context.widget.toString().contains('EditableText'));
}

void main() {
  testWidgets('compact: typing shows the four groups, debounced once', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);

    await _type(tester, 'aster');

    expect(
      _calls(bridge, 'search').map((BridgeCall c) => c.argument),
      <Object?>['aster'],
    );
    expect(find.text('Tracks (2)'), findsOneWidget);
    expect(find.text('Aster One'), findsOneWidget);
    expect(find.text('Albums (1)'), findsOneWidget);
    expect(find.text('Bloom'), findsOneWidget);
    expect(find.text('Artists (1)'), findsOneWidget);
    expect(find.text('Aster Mix'), findsOneWidget);
    expect(find.text('Playlists (1)'), findsOneWidget);
    // Rail item 3 is highlighted on the destination (§2.5).
    expect(find.byType(SearchPage), findsOneWidget);
  });

  testWidgets('wide: the title-bar field drives the page body', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _wide);

    await _type(tester, 'aster');

    expect(
      _calls(bridge, 'search').map((BridgeCall c) => c.argument),
      <Object?>['aster'],
    );
    expect(find.text('Tracks (2)'), findsOneWidget);
    expect(find.text('Aster One'), findsOneWidget);
    // No duplicate field on the page (§2.5).
    expect(
      find.descendant(
        of: find.byType(SearchPage),
        matching: find.byType(SearchBar),
      ),
      findsNothing,
    );
  });

  testWidgets('↓ moves into the results, arrows traverse, ↑ returns', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester, size: _wide);
    await _type(tester, 'aster');
    expect(FocusManager.instance.primaryFocus?.debugLabel, 'title-search');

    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      'search:track:/music/Aster One.flac',
      reason: '↓ in the field focuses the top hit (§9.3)',
    );

    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster Two'),
    );

    await _press(tester, LogicalKeyboardKey.arrowUp);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster One'),
    );

    await _press(tester, LogicalKeyboardKey.arrowUp);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      'title-search',
      reason: '↑ on the first row goes back to the field (§9.3)',
    );
  });

  testWidgets(
    'Enter plays the top hit from the field; row keys act on the row',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
      await _type(tester, 'aster');

      // Enter in the field plays the top hit (the track list from it).
      await _press(tester, LogicalKeyboardKey.enter);
      expect(_calls(bridge, 'playTracks'), hasLength(1));
      final Map<String, Object?> playArg =
          _calls(bridge, 'playTracks').single.argument! as Map<String, Object?>;
      expect(playArg['start'], 0);
      expect(playArg['kind'], 'search');

      // Move to the second track and queue it with Shift+Enter.
      await _press(tester, LogicalKeyboardKey.arrowDown);
      await _press(tester, LogicalKeyboardKey.arrowDown);
      await _press(tester, LogicalKeyboardKey.enter, shift: true);
      expect(_calls(bridge, 'addToQueue'), hasLength(1));
      expect(_calls(bridge, 'addToQueue').single.argument, <String>[
        '/music/Aster Two.flac',
      ]);

      // Ctrl+Enter on the row plays it next.
      await _press(tester, LogicalKeyboardKey.enter, control: true);
      expect(_calls(bridge, 'insertPlayNext'), hasLength(1));
    },
  );

  testWidgets('Shift+Enter in the field queues the top hit', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');

    await _press(tester, LogicalKeyboardKey.enter, shift: true);

    expect(_calls(bridge, 'addToQueue'), hasLength(1));
    expect(_calls(bridge, 'playTracks'), isEmpty);
  });

  testWidgets('Esc clears first (focus stays), then leaves the field', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    expect(find.text('Tracks (2)'), findsOneWidget);
    expect(_fieldHasFocus(), isTrue);

    // Round-1 coordinator decision: first Esc clears, second Esc leaves.
    await _press(tester, LogicalKeyboardKey.escape);
    expect(_fieldHasFocus(), isTrue, reason: 'clearing keeps field focus');
    expect(find.text('Tracks (2)'), findsNothing);
    expect(find.text('Search your library'), findsOneWidget);
    expect(containerOf(tester).read(searchControllerProvider).query, isEmpty);

    await _press(tester, LogicalKeyboardKey.escape);
    expect(_fieldHasFocus(), isFalse, reason: 'Esc on empty field leaves it');
  });

  testWidgets('no hits: Nothing matches + Try fewer words', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester, size: _compact);

    await _type(tester, 'zzzz');

    expect(find.text('Nothing matches “zzzz”'), findsOneWidget);
    expect(find.text('Try fewer words'), findsOneWidget);
  });

  testWidgets('a failed search shows Search failed and Try again recovers', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    bridge.searchError = StateError('boom');

    await _type(tester, 'aster');
    expect(find.text('Search failed'), findsOneWidget);

    bridge.searchError = null;
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.text('Search failed'), findsNothing);
    expect(find.text('Tracks (2)'), findsOneWidget);
  });

  testWidgets('type chips filter to one group', (WidgetTester tester) async {
    await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');

    await tester.tap(find.text('Albums'));
    await tester.pumpAndSettle();

    expect(find.text('Albums (1)'), findsOneWidget);
    expect(find.text('Tracks (2)'), findsNothing);
    expect(find.text('Aster One'), findsNothing);
    expect(find.text('Bloom'), findsOneWidget);
  });

  testWidgets('Show all expands a collapsed group in place', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(
      tester,
      size: _compact,
      tracks: List<TrackRow>.generate(10, (int i) => _track('Aster $i')),
    );
    await _type(tester, 'aster');

    expect(find.text('Tracks (10)'), findsOneWidget);
    expect(find.text('Show all 10'), findsOneWidget);
    expect(find.text('Aster 9', skipOffstage: false), findsNothing);

    await tester.tap(find.text('Show all 10'));
    await tester.pumpAndSettle();

    expect(find.text('Show all 10'), findsNothing);
    expect(find.text('Aster 9', skipOffstage: false), findsOneWidget);
  });

  testWidgets(
    'recent searches: recorded on activation, shown idle, removable',
    (WidgetTester tester) async {
      final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
      await _type(tester, 'aster');
      await _press(tester, LogicalKeyboardKey.enter);

      // Clearing the field returns to the idle state with the recent search.
      await tester.enterText(find.byType(SearchBar).first, '');
      await tester.pumpAndSettle();
      expect(find.text('Recent searches'), findsOneWidget);
      expect(find.text('aster'), findsOneWidget);

      // Tapping it runs it again.
      await tester.tap(find.text('aster'));
      await tester.pump(const Duration(milliseconds: 250));
      await tester.pumpAndSettle();
      expect(find.text('Tracks (2)'), findsOneWidget);
      expect(_calls(bridge, 'search').length, greaterThanOrEqualTo(2));

      // Remove it, then the idle state is the plain prompt again.
      await tester.enterText(find.byType(SearchBar).first, '');
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Remove recent search'));
      await tester.pumpAndSettle();
      expect(find.text('aster'), findsNothing);
      expect(find.text('Search your library'), findsOneWidget);
    },
  );

  testWidgets(
    'Ctrl+F focuses the compact field; / types into a focused field',
    (WidgetTester tester) async {
      await pumpApp(
        tester,
        size: _compact,
        albums: const <AlbumSummary>[_album],
        artists: const <ArtistSummary>[_artist],
        libraryTracks: <TrackRow>[_track('Aster One')],
      );

      await _press(tester, LogicalKeyboardKey.keyF, control: true);
      expect(find.byType(SearchPage), findsOneWidget);
      expect(_fieldHasFocus(), isTrue, reason: 'Ctrl+F focuses the field');

      // `/` while the field has focus must not trigger the search shortcut
      // (§9.1 rule 3): no focus request is bumped and the field keeps focus.
      // (Synthetic key events do not insert text in widget tests — insertion
      // rides the platform text-input channel — so the counter is the
      // observable: the tier-1 slash intent stays disabled in a field.)
      final int requests = containerOf(tester).read(searchFocusProvider);
      await _press(tester, LogicalKeyboardKey.slash);
      expect(find.byType(SearchPage), findsOneWidget);
      expect(_fieldHasFocus(), isTrue);
      expect(
        containerOf(tester).read(searchFocusProvider),
        requests,
        reason: '`/` must not fire while the search field has focus',
      );
    },
  );

  testWidgets('Enter while a newer query pends plays the new top hit', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    expect(find.text('Aster One'), findsOneWidget);

    // Type the refined query and hit Enter inside the debounce window:
    // the search runs now and the NEW top hit plays (round-1 blocker).
    await tester.enterText(find.byType(SearchBar).first, 'aster two');
    await _press(tester, LogicalKeyboardKey.enter);

    expect(_calls(bridge, 'playTracks'), hasLength(1));
    final Map<String, Object?> argument =
        _calls(bridge, 'playTracks').single.argument! as Map<String, Object?>;
    expect(argument['title'], 'aster two');
    expect(argument['keys'], <String>['/music/Aster Two.flac']);
    expect(argument['start'], 0);
    expect(containerOf(tester).read(searchControllerProvider).recents, <String>[
      'aster two',
    ], reason: 'the recorded recent is the query that produced the hit');
  });

  testWidgets('Enter on the first query plays instead of swallowing the key', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await tester.enterText(find.byType(SearchBar).first, 'aster');

    await _press(tester, LogicalKeyboardKey.enter);

    expect(_calls(bridge, 'playTracks'), hasLength(1));
  });

  testWidgets('Enter does nothing while the search is failed', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    bridge.searchError = StateError('boom');
    await _type(tester, 'aster two');
    expect(find.text('Search failed'), findsOneWidget);

    await _press(tester, LogicalKeyboardKey.enter);

    expect(
      _calls(bridge, 'playTracks'),
      isEmpty,
      reason: 'stale hits behind the error banner must not act',
    );
    expect(_calls(bridge, 'addToQueue'), isEmpty);
  });

  testWidgets('regaining the field resets the highlight to the top hit', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    await _press(tester, LogicalKeyboardKey.arrowDown);
    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster Two'),
    );

    // Click back into the field: the highlight returns to the top hit, so
    // the next ↓ lands on Aster One again (round-1 important).
    await tester.tap(find.byType(SearchBar).first);
    await tester.pumpAndSettle();
    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster One'),
    );
  });

  testWidgets('changing the type chip resets the highlight', (
    WidgetTester tester,
  ) async {
    const AlbumSummary second = AlbumSummary(
      key: 'Aster Grove\u001FAster',
      name: 'Aster Grove',
      artist: 'Aster',
      year: 2022,
      trackCount: 4,
      durationS: 800,
      artistKey: 'aster',
    );
    await _pumpSearch(
      tester,
      size: _compact,
      albums: const <AlbumSummary>[_album, second],
    );
    await _type(tester, 'aster');
    await _press(tester, LogicalKeyboardKey.arrowDown);
    await _press(tester, LogicalKeyboardKey.arrowDown);

    // Change the chip by invoking its callback directly, without moving
    // focus: only the filter-change reset can bring the highlight back
    // (round-2 nit: a tap moved focus and could mask a missing reset).
    final ChoiceChip chip = tester
        .widgetList<ChoiceChip>(find.byType(ChoiceChip))
        .firstWhere((ChoiceChip c) => (c.label as Text).data == 'Albums');
    chip.onSelected!(true);
    await tester.pumpAndSettle();

    final List<SearchAlbumTile> tiles = tester
        .widgetList<SearchAlbumTile>(find.byType(SearchAlbumTile))
        .toList();
    expect(tiles, hasLength(2));
    expect(
      tiles.first.isSelected,
      isTrue,
      reason: 'the first album kept the highlight after the filter change',
    );
    expect(tiles.last.isSelected, isFalse);
  });

  testWidgets('Expanded: one tap selects a track, a fast second tap plays', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _wide);
    await _type(tester, 'aster');

    await tester.tap(find.text('Aster Two'));
    await tester.pump();
    expect(
      _calls(bridge, 'playTracks'),
      isEmpty,
      reason: 'a single click on Expanded selects, never plays (§7.1)',
    );
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster Two'),
    );

    await tester.tap(find.text('Aster Two'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'playTracks'), hasLength(1));
  });

  testWidgets('IME composing owns Enter (Japanese/Vietnamese input)', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');

    final TextEditingController field = tester
        .widget<EditableText>(find.byType(EditableText).first)
        .controller;
    field.value = const TextEditingValue(
      text: 'aster',
      selection: TextSelection.collapsed(offset: 5),
      composing: TextRange(start: 0, end: 5),
    );
    await _press(tester, LogicalKeyboardKey.enter);
    expect(
      _calls(bridge, 'playTracks'),
      isEmpty,
      reason: 'Enter confirms the composition, never plays (round-1)',
    );

    field.value = const TextEditingValue(
      text: 'aster',
      selection: TextSelection.collapsed(offset: 5),
    );
    await _press(tester, LogicalKeyboardKey.enter);
    expect(_calls(bridge, 'playTracks'), hasLength(1));
  });

  testWidgets('wide track rows show the quality label', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester, size: _wide);
    await _type(tester, 'aster');
    expect(find.textContaining('FLAC 16/44.1'), findsWidgets);
  });

  testWidgets('Enter during a held search never activates the stale hit', (
    WidgetTester tester,
  ) async {
    // Round-2 important: the generation + resultsQuery re-checks in
    // activateTopHit. Removing either guard must fail this test.
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    bridge.searchGate = Completer<void>();

    await tester.enterText(find.byType(SearchBar).first, 'aster two');
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    expect(
      _calls(bridge, 'search').map((BridgeCall c) => c.argument),
      contains('aster two'),
      reason: 'Enter started the immediate search, now held at the gate',
    );

    // Typing again supersedes the in-flight query.
    containerOf(tester)
        .read(searchControllerProvider.notifier)
        .setQuery('aster three');
    bridge.searchGate!.complete();
    bridge.searchGate = null;
    await tester.pumpAndSettle();

    expect(
      _calls(bridge, 'playTracks'),
      isEmpty,
      reason: 'the superseded generation must not activate',
    );
    expect(_calls(bridge, 'addToQueue'), isEmpty);
  });

  testWidgets('Enter during a held search is cancelled by Esc too', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    bridge.searchGate = Completer<void>();

    await tester.enterText(find.byType(SearchBar).first, 'aster two');
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pump();
    bridge.searchGate!.complete();
    bridge.searchGate = null;
    await tester.pumpAndSettle();

    expect(
      _calls(bridge, 'playTracks'),
      isEmpty,
      reason: 'Esc superseded the query the held search belonged to',
    );
  });

  testWidgets('wide: clicking the title field resets the highlight', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(tester, size: _wide);
    await _type(tester, 'aster');
    await _press(tester, LogicalKeyboardKey.arrowDown);
    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster Two'),
    );

    await tester.tap(find.byType(SearchBar).first);
    await tester.pumpAndSettle();
    expect(FocusManager.instance.primaryFocus?.debugLabel, 'title-search');

    await _press(tester, LogicalKeyboardKey.arrowDown);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      contains('Aster One'),
      reason: 'the click reset the highlight to the top hit',
    );
  });

  testWidgets('wide: IME composing owns Enter in the title field too', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _wide);
    await _type(tester, 'aster');

    final TextEditingController titleField = tester
        .widget<EditableText>(find.byType(EditableText).first)
        .controller;
    titleField.value = const TextEditingValue(
      text: 'aster',
      selection: TextSelection.collapsed(offset: 5),
      composing: TextRange(start: 0, end: 5),
    );
    await _press(tester, LogicalKeyboardKey.enter);
    expect(_calls(bridge, 'playTracks'), isEmpty);

    titleField.value = const TextEditingValue(
      text: 'aster',
      selection: TextSelection.collapsed(offset: 5),
    );
    await _press(tester, LogicalKeyboardKey.enter);
    expect(_calls(bridge, 'playTracks'), hasLength(1));
  });

  testWidgets('explicit row Enter still acts while the search is failed', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');
    bridge.searchError = StateError('boom');
    await _type(tester, 'aster two');
    expect(find.text('Search failed'), findsOneWidget);
    expect(find.text('Aster One'), findsOneWidget);

    // Round-2 coordinator decision: only the field's Enter is guarded;
    // a deliberate row action on the visible rows runs normally.
    await _press(tester, LogicalKeyboardKey.arrowDown);
    await _press(tester, LogicalKeyboardKey.enter);
    expect(_calls(bridge, 'playTracks'), hasLength(1));
  });

  testWidgets('Go to artist uses the engine artist key from the DTO', (
    WidgetTester tester,
  ) async {
    await _pumpSearch(
      tester,
      size: _wide,
      tracks: <TrackRow>[_track('Aster One', artistKey: 'aster-xyz')],
      albums: const <AlbumSummary>[],
      artists: const <ArtistSummary>[],
    );
    await _type(tester, 'aster');

    await tester.tap(find.byType(ActionMenuButton).first);
    await tester.pumpAndSettle();
    expect(find.text('Go to artist'), findsOneWidget);
    await tester.tap(find.text('Go to artist'));
    await tester.pumpAndSettle();

    expect(
      containerOf(tester)
          .read(routerProvider)
          .routerDelegate
          .currentConfiguration
          .uri
          .path,
      '/library/artists/aster-xyz',
      reason: 'the DTO key, not a Dart-recomputed lowercase of the name',
    );
  });

  testWidgets('Medium on touch behaves like Compact: tap plays', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(800, 390),
      capabilities: const PlatformCapabilities(HostOs.android),
      albums: const <AlbumSummary>[_album],
      artists: const <ArtistSummary>[_artist],
      libraryTracks: <TrackRow>[_track('Aster One'), _track('Aster Two')],
      searchPlaylists: const <PlaylistHit>[_playlist],
    );
    containerOf(tester).read(routerProvider).go(SearchRoutes.search);
    await tester.pumpAndSettle();
    await _type(tester, 'aster');

    await tester.tap(find.text('Aster Two'));
    await tester.pumpAndSettle();

    expect(
      _calls(bridge, 'playTracks'),
      hasLength(1),
      reason: 'non-desktop Medium taps play like Compact (UX_SPEC §2.5)',
    );
  });

  testWidgets('tapping a track plays the result list from it (compact)', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _compact);
    await _type(tester, 'aster');

    await tester.tap(find.text('Aster Two'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'playTracks'), hasLength(1));
    final Map<String, Object?> argument =
        _calls(bridge, 'playTracks').single.argument! as Map<String, Object?>;
    expect(argument['start'], 1);
  });

  testWidgets('catalogue chords act on a focused track hit', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpSearch(tester, size: _wide);
    await _type(tester, 'aster');
    await _press(tester, LogicalKeyboardKey.arrowDown);
    final FocusNode topHit = FocusManager.instance.primaryFocus!;

    await _press(tester, LogicalKeyboardKey.keyL, control: true);
    expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
      '/music/Aster One.flac',
    ]);

    topHit.requestFocus();
    await tester.pump();
    await _press(tester, LogicalKeyboardKey.keyP, control: true);
    expect(find.byType(AddToPlaylistPicker), findsOneWidget);
    await _press(tester, LogicalKeyboardKey.escape);

    topHit.requestFocus();
    await tester.pump();
    await _press(tester, LogicalKeyboardKey.keyE, control: true);
    expect(find.byType(TagEditorDialog), findsOneWidget);
  });
}
