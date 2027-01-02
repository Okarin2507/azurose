/// S6 playlist detail (WP5.18, UX_SPEC §4.4): custom, Favorites and smart playlists, their
/// actions and their empty / not-found / error states.
@TestOn('vm')
library;

import 'dart:convert';
import 'dart:io';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/playlists/application/playlist_detail_state.dart';
import 'package:azurose/features/playlists/presentation/pages/playlist_detail_page.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

/// A valid 1×1 transparent PNG, so the header's cover resolves in a widget test.
String _writeCoverImage() {
  final Directory dir = Directory.systemTemp.createTempSync(
    'azurose-playlist-cover',
  );
  addTearDown(() => dir.deleteSync(recursive: true));
  final File file = File('${dir.path}/cover.png')
    ..writeAsBytesSync(
      base64Decode(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk'
        '+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
      ),
    );
  return file.path;
}

const List<TrackRow> _rows = <TrackRow>[
  TrackRow(
    key: '/music/one.flac',
    title: 'One',
    artist: 'Artist',
    album: 'Album',
    durationS: 200,
    trackNumber: 1,
    discNumber: 1,
  ),
  TrackRow(
    key: '/music/two.flac',
    title: 'Two',
    artist: 'Artist',
    album: 'Album',
    durationS: 210,
    trackNumber: 2,
    discNumber: 1,
  ),
];

CollectionsSnapshot _collections({
  List<String> liked = const <String>['/music/one.flac'],
  List<PlaylistData> playlists = const <PlaylistData>[
    PlaylistData(
      id: 7,
      name: 'Road trip',
      trackIds: <String>['/music/one.flac', '/music/two.flac'],
    ),
  ],
  List<SmartPlaylistData> smart = const <SmartPlaylistData>[
    SmartPlaylistData(
      id: 3,
      name: 'Recently added',
      matchAll: true,
      rules: <SmartRuleData>[
        SmartRuleData(field: 'added', op: 'within', value: '30d'),
      ],
      sort: 'added_desc',
      limit: 50,
    ),
  ],
}) => CollectionsSnapshot(
  generation: 1,
  liked: liked,
  playlists: playlists,
  smart: smart,
);

class _Harness {
  _Harness(this.bridge, this.container);

  final FakeBridge bridge;
  final ProviderContainer container;
}

Future<_Harness> _pump(
  WidgetTester tester, {
  required PlaylistRef playlist,
  Size size = const Size(1200, 900),
  CollectionsSnapshot? collections,
  Map<int, List<TrackRow>>? playlistTracks,
  Map<int, List<TrackRow>>? smartTracks,
  List<TrackRow> likedTracks = _rows,
  Object? tracksPageError,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: testSnapshot(seq: 1),
    playlistTracks: playlistTracks ?? <int, List<TrackRow>>{7: _rows},
    smartPlaylistTracks: smartTracks ?? <int, List<TrackRow>>{3: _rows},
    likedTracks: likedTracks,
  );
  bridge.collectionsResult = collections ?? _collections();
  bridge.tracksPageError = tracksPageError;
  addTearDown(bridge.dispose);
  final ProviderContainer container = ProviderContainer(
    overrides: [
      bridgeProvider.overrideWithValue(bridge),
      bridgeInfoProvider.overrideWithValue(testBridgeInfo),
    ],
  );
  addTearDown(container.dispose);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: PlaylistDetailPage(playlist: playlist),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return _Harness(bridge, container);
}

/// Rows reorder by press-and-hold drag (`ReorderableDelayedDragStartListener`):
/// hold past `kLongPressTimeout`, then drag in stepped moves.
Future<void> _dragRow(WidgetTester tester, String title, Offset offset) async {
  final Offset from = tester.getCenter(find.text(title).first);
  final TestGesture gesture = await tester.startGesture(from);
  await tester.pump(kLongPressTimeout + const Duration(milliseconds: 50));
  for (int step = 1; step <= 8; step++) {
    await gesture.moveTo(Offset.lerp(from, from + offset, step / 8)!);
    await tester.pump();
  }
  await gesture.up();
  await tester.pumpAndSettle();
}

/// Focuses a track row by `Tab` traversal (the detail header's buttons come
/// first, then the rows).
Future<void> _focusTrack(WidgetTester tester, String title) async {
  for (int step = 0; step < 20; step++) {
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pumpAndSettle();
    final BuildContext context = tester.element(find.text(title).first);
    if (Focus.maybeOf(context)?.hasFocus ?? false) {
      return;
    }
  }
  fail('could not focus the "$title" row');
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

/// Row actions (remove, drag handle) appear on hover (UX_SPEC §4.2).
Future<void> _hover(WidgetTester tester, String text) async {
  final TestGesture gesture = await tester.createGesture(
    kind: PointerDeviceKind.mouse,
  );
  await gesture.addPointer(location: Offset.zero);
  addTearDown(gesture.removePointer);
  await gesture.moveTo(tester.getCenter(find.text(text)));
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('a custom playlist shows its rows and plays from a row', (
    WidgetTester tester,
  ) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
    );

    expect(find.text('Road trip'), findsOneWidget);
    expect(find.text('One'), findsOneWidget);
    expect(find.text('Two'), findsOneWidget);
    expect(find.text('2 tracks · 6:50'), findsOneWidget);

    await tester.tap(find.text('Two'));
    await tester.pump();

    final BridgeCall call = _calls(harness.bridge, 'playScope').single;
    final Map<String, Object?> args = call.argument! as Map<String, Object?>;
    expect((args['scope']! as TrackScope).kind, TrackScopeKind.playlist);
    expect((args['scope']! as TrackScope).id, 7);
    expect(args['start'], 1);
  });

  testWidgets('hovering a row shows only the ⋮ menu and remove offers Undo', (
    WidgetTester tester,
  ) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
    );

    await _hover(tester, 'One');
    expect(find.byTooltip('Drag to reorder'), findsNothing);
    expect(find.byTooltip('Remove from this playlist'), findsNothing);

    // The header menu is index 0; row 1's ⋮ button is index 1.
    await tester.tap(find.byTooltip('More options').at(1));
    await tester.pumpAndSettle();
    expect(find.text('Move down'), findsOneWidget);
    await tester.tap(find.text('Remove from this playlist'));
    await tester.pumpAndSettle();

    expect(
      _calls(harness.bridge, 'removeTrackFromPlaylist').single.argument,
      '<7:/music/one.flac>',
    );
    final SnackMessage message = harness.container
        .read(actionSnackBarProvider)
        .current
        .value!;
    expect(message.text, 'Removed from “Road trip”');
    expect(message.actionLabel, 'Undo');

    message.onAction!();
    await tester.pumpAndSettle();
    expect(
      _calls(harness.bridge, 'addTracksToPlaylist').single.argument,
      '<7:1>',
    );
    expect(
      _calls(harness.bridge, 'setPlaylistOrder').single.argument,
      <String, Object>{
        'playlistId': 7,
        'trackIds': <String>['/music/one.flac', '/music/two.flac'],
      },
    );
  });

  testWidgets('dragging a row calls SetPlaylistOrder', (
    WidgetTester tester,
  ) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
    );

    await _dragRow(tester, 'One', const Offset(0, 120));

    final BridgeCall call = _calls(harness.bridge, 'setPlaylistOrder').single;
    expect(call.argument, <String, Object>{
      'playlistId': 7,
      'trackIds': <String>['/music/two.flac', '/music/one.flac'],
    });
  });

  testWidgets(
    'the custom header omits playlist badge, duplicate rename button, and export',
    (WidgetTester tester) async {
      await _pump(tester, playlist: const PlaylistRef.custom(7));

      expect(find.text('Playlist'), findsNothing);
      expect(find.byTooltip('Add to queue'), findsOneWidget);
      expect(find.byTooltip('Rename'), findsNothing);
      expect(find.byTooltip('Export as M3U8'), findsNothing);
    },
  );

  testWidgets('the compact playlist header stacks cleanly without overflow', (
    WidgetTester tester,
  ) async {
    await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
      size: const Size(400, 800),
    );

    expect(find.text('Playlist'), findsNothing);
    expect(find.text('Road trip'), findsOneWidget);
    expect(find.text('Play'), findsOneWidget);
    expect(find.text('Shuffle'), findsOneWidget);
    expect(find.byTooltip('Add to queue'), findsOneWidget);
    // Compact rows keep the trailing chrome minimal (no inline ≡ handle or ×).
    expect(find.byTooltip('Drag to reorder'), findsNothing);
    expect(find.byTooltip('Remove from this playlist'), findsNothing);
    // Compact playlist management menu lives in the AppBar.
    await tester.tap(
      find.descendant(
        of: find.byType(AppBar),
        matching: find.byTooltip('More options'),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Rename'), findsOneWidget);
    expect(find.text('Play next'), findsNothing);
    expect(find.text('Export as M3U8'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('the header menu changes and removes the cover', (
    WidgetTester tester,
  ) async {
    final String cover = _writeCoverImage();
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
      collections: _collections(
        playlists: <PlaylistData>[
          PlaylistData(
            id: 7,
            name: 'Road trip',
            trackIds: const <String>['/music/one.flac', '/music/two.flac'],
            coverArt: cover,
          ),
        ],
      ),
    );
    harness.bridge.pickedCoverImage = '/tmp/cover.png';

    await tester.tap(find.byTooltip('More options').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Change cover…'));
    await tester.pumpAndSettle();

    expect(
      _calls(harness.bridge, 'setPlaylistCover').single.argument,
      <String, Object>{'playlistId': 7, 'imagePath': '/tmp/cover.png'},
    );

    await tester.tap(find.byTooltip('More options').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove cover'));
    await tester.pumpAndSettle();

    expect(_calls(harness.bridge, 'removePlaylistCover').single.argument, 7);
  });

  testWidgets('the header menu omits playback and individual export actions', (
    WidgetTester tester,
  ) async {
    await _pump(tester, playlist: const PlaylistRef.custom(7));

    await tester.tap(find.byTooltip('More options').first);
    await tester.pumpAndSettle();

    expect(find.text('Rename'), findsOneWidget);
    expect(find.text('Change cover…'), findsOneWidget);
    expect(find.text('Delete playlist'), findsOneWidget);
    expect(find.text('Export as M3U8'), findsNothing);
    expect(find.text('Export as ZIP'), findsNothing);
    expect(find.text('Play next'), findsNothing);
    expect(find.text('Add to queue'), findsNothing);
  });

  testWidgets('Favorites reorders through SetLikedOrder', (
    WidgetTester tester,
  ) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.liked(),
    );

    await _dragRow(tester, 'One', const Offset(0, 120));

    expect(_calls(harness.bridge, 'setLikedOrder').single.argument, <String>[
      '/music/two.flac',
      '/music/one.flac',
    ]);
  });

  testWidgets('a smart playlist is read-only and opens the rule editor', (
    WidgetTester tester,
  ) async {
    await _pump(tester, playlist: const PlaylistRef.smart(3));

    expect(find.text('Recently added'), findsOneWidget);
    expect(find.text('Smart playlist'), findsNothing);
    expect(find.byTooltip('Drag to reorder'), findsNothing);
    expect(find.byTooltip('Remove from this playlist'), findsNothing);

    await tester.tap(find.text('Edit rules…'));
    await tester.pumpAndSettle();
    expect(find.text('Edit smart playlist'), findsOneWidget);
  });

  testWidgets('an empty playlist shows the empty state', (
    WidgetTester tester,
  ) async {
    await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
      playlistTracks: <int, List<TrackRow>>{7: <TrackRow>[]},
      collections: _collections(
        playlists: const <PlaylistData>[
          PlaylistData(id: 7, name: 'Road trip', trackIds: <String>[]),
        ],
      ),
    );

    expect(find.text('This playlist is empty'), findsOneWidget);
    expect(find.text('Add songs'), findsOneWidget);
  });

  testWidgets('a missing playlist shows the not-found state', (
    WidgetTester tester,
  ) async {
    await _pump(
      tester,
      playlist: const PlaylistRef.custom(99),
      collections: _collections(playlists: const <PlaylistData>[]),
    );

    expect(find.text('This playlist is not here any more'), findsOneWidget);
  });

  testWidgets('Delete on a focused row removes it from the playlist', (
    WidgetTester tester,
  ) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
    );
    await _focusTrack(tester, 'One');

    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await tester.pumpAndSettle();

    expect(
      _calls(harness.bridge, 'removeTrackFromPlaylist').single.argument,
      '<7:/music/one.flac>',
    );
  });

  testWidgets('Alt+Down moves a focused row down', (WidgetTester tester) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
    );
    await _focusTrack(tester, 'One');

    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await tester.pumpAndSettle();

    expect(
      _calls(harness.bridge, 'setPlaylistOrder').single.argument,
      <String, Object>{
        'playlistId': 7,
        'trackIds': <String>['/music/two.flac', '/music/one.flac'],
      },
    );
  });

  testWidgets('Ctrl+E opens the tag editor for a focused row', (
    WidgetTester tester,
  ) async {
    await _pump(tester, playlist: const PlaylistRef.custom(7));
    await _focusTrack(tester, 'One');

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyE);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.text('Edit tags'), findsOneWidget);
  });

  testWidgets('a picker failure shows an error snackbar', (
    WidgetTester tester,
  ) async {
    final _Harness harness = await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
    );
    harness.bridge.pickersError = FakeBridgeError(
      FakeBridgeErrorCode.invalidArgument,
      'no portal',
    );

    await tester.tap(find.byTooltip('More options').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Change cover…'));
    await tester.pumpAndSettle();

    expect(_calls(harness.bridge, 'setPlaylistCover'), isEmpty);
    expect(
      harness.container.read(actionSnackBarProvider).current.value!.text,
      "Couldn't open the file picker",
    );
  });

  testWidgets('a duplicate track id renders twice without a key clash', (
    WidgetTester tester,
  ) async {
    await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
      playlistTracks: <int, List<TrackRow>>{
        7: <TrackRow>[_rows.first, _rows.first],
      },
      collections: _collections(
        playlists: const <PlaylistData>[
          PlaylistData(
            id: 7,
            name: 'Road trip',
            trackIds: <String>['/music/one.flac', '/music/one.flac'],
          ),
        ],
      ),
    );

    expect(tester.takeException(), isNull);
    expect(find.text('One'), findsNWidgets(2));
  });

  testWidgets('a failed track read offers Retry', (WidgetTester tester) async {
    await _pump(
      tester,
      playlist: const PlaylistRef.custom(7),
      tracksPageError: StateError('read failed'),
    );

    expect(find.text("Can't load this playlist"), findsOneWidget);
    expect(find.text('Try again'), findsOneWidget);
  });

  testWidgets('Retry refreshes a failed collections read', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    bridge.collectionsResult = _collections();
    bridge.collectionsError = FakeBridgeError(
      FakeBridgeErrorCode.invalidArgument,
      'read failed',
    );
    addTearDown(bridge.dispose);
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(1200, 900);
    addTearDown(tester.view.reset);
    final ProviderContainer container = ProviderContainer(
      overrides: [
        bridgeProvider.overrideWithValue(bridge),
        bridgeInfoProvider.overrideWithValue(testBridgeInfo),
      ],
    );
    addTearDown(container.dispose);
    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: container,
        child: const MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: PlaylistDetailPage(playlist: PlaylistRef.custom(7)),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text("Can't load this playlist"), findsOneWidget);
    final int reads = _calls(bridge, 'collections').length;
    bridge.collectionsError = null;
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'collections').length, greaterThan(reads));
  });

  testWidgets('an embedded missing playlist resets the selection', (
    WidgetTester tester,
  ) async {
    bool reset = false;
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = const Size(1200, 900);
    addTearDown(tester.view.reset);
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    bridge.collectionsResult = _collections(playlists: const <PlaylistData>[]);
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [
        bridgeProvider.overrideWithValue(bridge),
        bridgeInfoProvider.overrideWithValue(testBridgeInfo),
      ],
    );
    addTearDown(container.dispose);
    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: container,
        child: MaterialApp(
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: PlaylistDetailPage(
            playlist: const PlaylistRef.custom(99),
            embedded: true,
            onResetSelection: () => reset = true,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('This playlist is not here any more'), findsOneWidget);
    await tester.tap(find.text('Back to Playlists'));
    await tester.pumpAndSettle();
    expect(reset, isTrue);
  });
}
