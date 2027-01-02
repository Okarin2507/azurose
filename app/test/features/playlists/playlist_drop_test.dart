/// Desktop drops onto the playlist master list (WP5.14, UX_SPEC §5.4): a
/// custom row adds tracks (a track, a selection or a whole album), Favorites
/// only adds, and a smart playlist refuses the drop.
@TestOn('vm')
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/core/actions/catalogue_drag_source.dart';
import 'package:azurose/features/playlists/presentation/pages/playlists_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';

const String _albumKey = 'Album\u001FArtist';

const CatalogueDrag _tracks = CatalogueDrag(
  trackKeys: <String>['/music/one.flac', '/music/two.flac'],
  title: '2 tracks',
  count: 2,
);

const CatalogueDrag _album = CatalogueDrag(
  albumKeys: <String>[_albumKey],
  title: 'Album',
  count: 2,
);

CollectionsSnapshot _collections() => const CollectionsSnapshot(
  generation: 1,
  liked: <String>['/music/one.flac'],
  playlists: <PlaylistData>[
    PlaylistData(
      id: 7,
      name: 'Road trip',
      trackIds: <String>['/music/old.flac'],
    ),
  ],
  smart: <SmartPlaylistData>[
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
);

const List<TrackRow> _albumRows = <TrackRow>[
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

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Future<(FakeBridge, ProviderContainer)> _pumpPage(
  WidgetTester tester, {
  required CatalogueDrag drag,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1000, 800);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: testSnapshot(seq: 1),
    albumTracks: <String, List<TrackRow>>{_albumKey: _albumRows},
  );
  bridge.collectionsResult = _collections();
  addTearDown(bridge.dispose);
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Scaffold(
          body: Column(
            children: <Widget>[
              SizedBox(
                height: 80,
                child: Center(
                  child: CatalogueDragSource(
                    drag: drag,
                    child: const Text('Drag me'),
                  ),
                ),
              ),
              const Expanded(child: PlaylistsPage()),
            ],
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return (bridge, container);
}

/// Drags the source onto the centre of [target] in small steps, the way a
/// pointer would.
Future<void> _dragOnto(WidgetTester tester, Finder target) async {
  final Offset from = tester.getCenter(find.text('Drag me'));
  final Offset to = tester.getCenter(target);
  final TestGesture gesture = await tester.startGesture(from);
  await tester.pump();
  for (int step = 1; step <= 8; step++) {
    await gesture.moveTo(Offset.lerp(from, to, step / 8)!);
    await tester.pump();
  }
  await gesture.up();
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('a track selection dropped on a custom playlist is added', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
      drag: _tracks,
    );

    await _dragOnto(tester, find.text('Road trip'));

    expect(_calls(bridge, 'addTracksToPlaylist').single.argument, '<7:2>');
    expect(
      container.read(actionSnackBarProvider).current.value!.text,
      'Added to “Road trip”',
    );
  });

  testWidgets('an album dropped on a custom playlist resolves its tracks', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
      drag: _album,
    );

    await _dragOnto(tester, find.text('Road trip'));

    // The Expanded pane also loads Favorites on first paint; the drop must
    // resolve exactly one album page.
    final List<TrackScope> scopes = _calls(bridge, 'tracksPage')
        .map(
          (BridgeCall call) =>
              (call.argument! as Map<String, Object?>)['scope']! as TrackScope,
        )
        .toList(growable: false);
    expect(
      scopes.where((TrackScope scope) => scope.kind == TrackScopeKind.album),
      hasLength(1),
    );
    expect(_calls(bridge, 'addTracksToPlaylist').single.argument, '<7:2>');
    expect(
      container.read(actionSnackBarProvider).current.value!.text,
      'Added to “Road trip”',
    );
  });

  testWidgets('a smart playlist refuses the drop without a snackbar', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
      drag: _tracks,
    );

    await _dragOnto(tester, find.text('Recently added'));

    expect(_calls(bridge, 'addTracksToPlaylist'), isEmpty);
    expect(container.read(actionSnackBarProvider).current.value, isNull);
  });

  testWidgets('the Favorites row adds only unliked tracks', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
      drag: _tracks,
    );

    await _dragOnto(tester, find.text('Favorites').first);

    expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
      '/music/two.flac',
    ]);
    expect(
      container.read(actionSnackBarProvider).current.value!.text,
      'Added to “Favorites”',
    );
  });

  testWidgets('a drop that outlives its page changes nothing more', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpPage(
      tester,
      drag: _tracks,
    );
    final int collectionsReads = _calls(bridge, 'collections').length;
    final Completer<void> gate = Completer<void>();
    bridge.addTracksToPlaylistGate = gate;

    final Offset from = tester.getCenter(find.text('Drag me'));
    final Offset to = tester.getCenter(find.text('Road trip'));
    final TestGesture gesture = await tester.startGesture(from);
    await tester.pump();
    for (int step = 1; step <= 8; step++) {
      await gesture.moveTo(Offset.lerp(from, to, step / 8)!);
      await tester.pump();
    }
    await gesture.up();
    await tester.pump();
    expect(_calls(bridge, 'addTracksToPlaylist'), hasLength(1));

    // The page goes away while the engine call is still in flight; the
    // handler must not touch its widget ref or the notifier afterwards.
    await tester.pumpWidget(const SizedBox());
    gate.complete();
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'collections'), hasLength(collectionsReads));
    expect(container.read(actionSnackBarProvider).current.value, isNotNull);
  });
}
