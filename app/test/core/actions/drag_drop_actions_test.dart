/// Desktop drop commands (WP5.14, UX_SPEC §5.4): album resolution, playlist
/// and Favorites adds, and the Play next insertion arithmetic.
@TestOn('vm')
library;

import 'package:azurose/core/actions/drag_drop_actions.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/util/catalogue_drag.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

const CatalogueDrag _albumDrag = CatalogueDrag(
  albumKey: 'Album\u001FArtist',
  title: 'Album',
  count: 2,
);

const CatalogueDrag _trackDrag = CatalogueDrag(
  trackKeys: <String>['/music/one.flac', '/music/two.flac'],
  title: '2 tracks',
  count: 2,
);

List<TrackRow> _albumRows() => const <TrackRow>[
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

void main() {
  late FakeBridge bridge;
  late ProviderContainer container;

  setUp(() {
    bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1),
      albumTracks: <String, List<TrackRow>>{'Album\u001FArtist': _albumRows()},
    );
    container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(bridge.dispose);
    addTearDown(container.dispose);
  });

  ActionSnackBarService snackBar() => container.read(actionSnackBarProvider);

  test('an album resolves through the paged query in stored order', () async {
    final List<String> keys = await container
        .read(dragDropActionsProvider)
        .trackKeys(_albumDrag);

    expect(keys, <String>['/music/one.flac', '/music/two.flac']);
    final List<BridgeCall> pages = _calls(bridge, 'tracksPage');
    expect(pages, hasLength(1));
    final Map<String, Object> argument =
        pages.single.argument! as Map<String, Object>;
    final TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.album);
    expect(scope.key, 'Album\u001FArtist');
    expect(argument['sort'], LibrarySort.addedDesc);
  });

  test('a track payload resolves without a bridge read', () async {
    final List<String> keys = await container
        .read(dragDropActionsProvider)
        .trackKeys(_trackDrag);

    expect(keys, <String>['/music/one.flac', '/music/two.flac']);
    expect(_calls(bridge, 'tracksPage'), isEmpty);
  });

  test('a playlist drop adds every resolved track and confirms', () async {
    final bool added = await container
        .read(dragDropActionsProvider)
        .addToPlaylist(7, _albumDrag, confirmation: 'Added to “Road trip”');

    expect(added, isTrue);
    expect(_calls(bridge, 'addTracksToPlaylist').single.argument, '<7:2>');
    expect(snackBar().current.value!.text, 'Added to “Road trip”');
  });

  test('a Favorites drop adds only the not-yet-liked tracks', () async {
    final bool added = await container
        .read(dragDropActionsProvider)
        .addToFavorites(
          _albumDrag,
          liked: <String>{'/music/one.flac'},
          confirmation: 'Added to “Favorites”',
        );

    expect(added, isTrue);
    expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
      '/music/two.flac',
    ]);
    expect(snackBar().current.value!.text, 'Added to “Favorites”');
  });

  test('an all-liked Favorites drop changes nothing', () async {
    final bool added = await container
        .read(dragDropActionsProvider)
        .addToFavorites(
          _albumDrag,
          liked: <String>{'/music/one.flac', '/music/two.flac'},
          confirmation: 'Added to “Favorites”',
        );

    expect(added, isFalse);
    expect(_calls(bridge, 'toggleLikeTracks'), isEmpty);
    expect(snackBar().current.value, isNull);
  });

  test('a queue drop appends when the pointer is outside Play next', () async {
    final bool added = await container
        .read(dragDropActionsProvider)
        .addToQueue(
          _trackDrag,
          playNextLen: 3,
          confirmation: (int count) => '$count queued',
        );

    expect(added, isTrue);
    expect(_calls(bridge, 'addToQueue').single.argument, <String>[
      '/music/one.flac',
      '/music/two.flac',
    ]);
    expect(_calls(bridge, 'moveInQueue'), isEmpty);
    expect(snackBar().current.value!.text, '2 queued');
  });

  test('a queue drop at a Play next row moves the block into place', () async {
    final bool added = await container
        .read(dragDropActionsProvider)
        .addToQueue(
          _trackDrag,
          playNextLen: 3,
          playNextIndex: 1,
          confirmation: (int count) => '$count queued',
        );

    expect(added, isTrue);
    final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
    expect(moves, hasLength(2));
    expect(moves[0].argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 3,
      'toSection': 'playNext',
      'toIndex': 1,
    });
    expect(moves[1].argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 4,
      'toSection': 'playNext',
      'toIndex': 2,
    });
  });
}
