/// Desktop drop commands (WP5.14, UX_SPEC §5.4): album resolution (single and
/// multi), playlist and Favorites adds, and the Play next insertion
/// arithmetic including the engine's dropped played prefix.
@TestOn('vm')
library;

import 'dart:async';

import 'package:azurose/core/actions/drag_drop_actions.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

const String _firstAlbum = 'Album\u001FArtist';
const String _secondAlbum = 'Second\u001FArtist';

const CatalogueDrag _albumDrag = CatalogueDrag(
  albumKeys: <String>[_firstAlbum],
  title: 'Album',
  count: 2,
);

const CatalogueDrag _twoAlbumsDrag = CatalogueDrag(
  albumKeys: <String>[_firstAlbum, _secondAlbum],
  title: 'Album',
  count: 3,
);

const CatalogueDrag _trackDrag = CatalogueDrag(
  trackKeys: <String>['/music/one.flac', '/music/two.flac'],
  title: '2 tracks',
  count: 2,
);

TrackRow _row(String key, String title, int number) => TrackRow(
  key: key,
  title: title,
  artist: 'Artist',
  album: 'Album',
  durationS: 200,
  trackNumber: number,
  discNumber: 1,
);

List<TrackRow> _albumRows() => <TrackRow>[
  _row('/music/one.flac', 'One', 1),
  _row('/music/two.flac', 'Two', 2),
];

QueueState _queue({
  required int playNextLen,
  int playNextPos = 0,
  QueueRef? currentRef,
  int sourceLen = 4,
}) => QueueState(
  revision: 1,
  playNextLen: playNextLen,
  sourceLen: sourceLen,
  playNextPos: playNextPos,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: true,
  currentRef: currentRef,
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  late FakeBridge bridge;
  late ProviderContainer container;

  setUp(() {
    bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1),
      albumTracks: <String, List<TrackRow>>{
        _firstAlbum: _albumRows(),
        _secondAlbum: <TrackRow>[_row('/music/three.flac', 'Three', 1)],
      },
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
    expect(scope.key, _firstAlbum);
    expect(argument['sort'], LibrarySort.addedDesc);
  });

  test('a multi-album drag resolves every album in selection order', () async {
    final List<String> keys = await container
        .read(dragDropActionsProvider)
        .trackKeys(_twoAlbumsDrag);

    expect(keys, <String>[
      '/music/one.flac',
      '/music/two.flac',
      '/music/three.flac',
    ]);
    expect(_calls(bridge, 'tracksPage'), hasLength(2));
  });

  test('a track payload resolves without a bridge read', () async {
    final List<String> keys = await container
        .read(dragDropActionsProvider)
        .trackKeys(_trackDrag);

    expect(keys, <String>['/music/one.flac', '/music/two.flac']);
    expect(_calls(bridge, 'tracksPage'), isEmpty);
  });

  test(
    'a failing album read is reported as a failed drop, never thrown',
    () async {
      bridge.tracksPageError = const FormatException('engine closed');

      final List<String> keys = await container
          .read(dragDropActionsProvider)
          .trackKeys(_albumDrag);
      expect(keys, isEmpty);

      final bool added = await container
          .read(dragDropActionsProvider)
          .addToPlaylist(7, _albumDrag, confirmation: 'Added to “Road trip”');
      expect(added, isFalse);
      expect(_calls(bridge, 'addTracksToPlaylist'), isEmpty);
      expect(snackBar().current.value, isNull);
    },
  );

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
          queue: _queue(playNextLen: 3),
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

  test(
    'a drop before an unplayed Play next row moves the block into place',
    () async {
      final bool added = await container
          .read(dragDropActionsProvider)
          .addToQueue(
            _trackDrag,
            queue: _queue(playNextLen: 3),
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
    },
  );

  test(
    'a header drop with a Play next current uses the visible start',
    () async {
      final bool added = await container
          .read(dragDropActionsProvider)
          .addToQueue(
            _trackDrag,
            // Current is Play next row 1, so row 0 already played. The header
            // maps to pane.playNextStart = 2; the engine drops nothing.
            queue: _queue(
              playNextLen: 3,
              playNextPos: 2,
              currentRef: const QueueRef(
                section: QueueSection.playNext,
                index: 1,
              ),
            ),
            playNextIndex: 2,
            confirmation: (int count) => '$count queued',
          );

      expect(added, isTrue);
      expect(_calls(bridge, 'moveInQueue').first.argument, <String, Object>{
        'fromSection': 'playNext',
        'fromIndex': 3,
        'toSection': 'playNext',
        'toIndex': 2,
      });
    },
  );

  test(
    'a source current shifts the block past the dropped played prefix',
    () async {
      final bool added = await container
          .read(dragDropActionsProvider)
          .addToQueue(
            _trackDrag,
            // Current is in the source and two user rows already played: the
            // engine drains them before appending, so indexes shift by 2.
            queue: _queue(
              playNextLen: 3,
              playNextPos: 2,
              currentRef: const QueueRef(
                section: QueueSection.source,
                index: 1,
              ),
            ),
            playNextIndex: 2,
            confirmation: (int count) => '$count queued',
          );

      expect(added, isTrue);
      final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
      expect(moves, hasLength(2));
      expect(moves[0].argument, <String, Object>{
        'fromSection': 'playNext',
        'fromIndex': 1,
        'toSection': 'playNext',
        'toIndex': 0,
      });
      expect(moves[1].argument, <String, Object>{
        'fromSection': 'playNext',
        'fromIndex': 2,
        'toSection': 'playNext',
        'toIndex': 1,
      });
    },
  );

  test('the snackbar waits for the whole insertion to finish', () async {
    bridge.moveInQueueGate = Completer<void>();
    final Future<bool> drop = container
        .read(dragDropActionsProvider)
        .addToQueue(
          _trackDrag,
          queue: _queue(playNextLen: 3),
          playNextIndex: 1,
          confirmation: (int count) => '$count queued',
        );
    await Future<void>.delayed(Duration.zero);
    expect(_calls(bridge, 'moveInQueue'), hasLength(1));
    expect(snackBar().current.value, isNull);

    bridge.moveInQueueGate!.complete();
    expect(await drop, isTrue);
    expect(snackBar().current.value!.text, '2 queued');
  });
}
