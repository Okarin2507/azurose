/// Desktop drops onto the Up next pane (WP5.14, UX_SPEC §5.4): a drop on a
/// Play next row or its header inserts at the visible position (including the
/// engine's dropped played prefix), anywhere else appends, and the internal
/// reorder keeps its own resolver.
@TestOn('vm')
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/actions/catalogue_drag.dart';
import 'package:azurose/core/actions/catalogue_drag_source.dart';
import 'package:azurose/features/player/presentation/widgets/queue/up_next_tab.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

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

Track _track(String key, String title) => Track(
  key: key,
  title: title,
  artist: 'Artist',
  album: 'Album',
  durationS: 200,
);

final Track _current = _track('/music/current.flac', 'Current');

/// Source current, two Play next rows queued.
AppSnapshot _sourceSnapshot() => testSnapshot(
  seq: 1,
  current: _current,
  playing: true,
  durationS: 180,
  queue: const QueueState(
    revision: 1,
    playNextLen: 2,
    sourceLen: 4,
    playNextPos: 0,
    shuffle: false,
    repeat: RepeatMode.off,
    canNext: true,
    canPrevious: true,
    sourceTitle: 'Afterglow',
    sourceCursor: 1,
    upcomingSourceStart: 2,
    currentRef: QueueRef(section: QueueSection.source, index: 1),
  ),
);

/// The playing row is Play next row 1 of three; row 0 already played.
AppSnapshot _playNextCurrentSnapshot() => testSnapshot(
  seq: 1,
  current: _track('/music/user-two.flac', 'User Two'),
  playing: true,
  durationS: 180,
  queue: const QueueState(
    revision: 1,
    playNextLen: 3,
    sourceLen: 4,
    playNextPos: 2,
    shuffle: false,
    repeat: RepeatMode.off,
    canNext: true,
    canPrevious: true,
    sourceTitle: 'Afterglow',
    sourceCursor: 1,
    upcomingSourceStart: 2,
    currentRef: QueueRef(section: QueueSection.playNext, index: 1),
  ),
);

/// Source current after two user rows already played (`playNextPos` = 2).
AppSnapshot _playedPrefixSnapshot() => testSnapshot(
  seq: 1,
  current: _current,
  playing: true,
  durationS: 180,
  queue: const QueueState(
    revision: 1,
    playNextLen: 3,
    sourceLen: 4,
    playNextPos: 2,
    shuffle: false,
    repeat: RepeatMode.off,
    canNext: true,
    canPrevious: true,
    sourceTitle: 'Afterglow',
    sourceCursor: 1,
    upcomingSourceStart: 2,
    currentRef: QueueRef(section: QueueSection.source, index: 1),
  ),
);

List<Track> _userTracks(int count) => <Track>[
  for (int i = 1; i <= count; i++) _track('/music/user-$i.flac', 'User $i'),
];

List<Track> _sourceTracks() => <Track>[
  _track('/music/source-one.flac', 'Source One'),
  _track('/music/source-two.flac', 'Source Two'),
  _track('/music/source-three.flac', 'Source Three'),
  _track('/music/source-four.flac', 'Source Four'),
];

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Future<FakeBridge> _pumpPane(
  WidgetTester tester, {
  required CatalogueDrag drag,
  AppSnapshot? snapshot,
  int playNextTracks = 2,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1200, 900);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: snapshot ?? _sourceSnapshot(),
  );
  bridge.playNextQueueTracks = _userTracks(playNextTracks);
  bridge.sourceQueueTracks = _sourceTracks();
  bridge.albumTracks[_albumKey] = <TrackRow>[
    const TrackRow(
      key: '/music/one.flac',
      title: 'One',
      artist: 'Artist',
      album: 'Album',
      durationS: 200,
      trackNumber: 1,
      discNumber: 1,
    ),
    const TrackRow(
      key: '/music/two.flac',
      title: 'Two',
      artist: 'Artist',
      album: 'Album',
      durationS: 210,
      trackNumber: 2,
      discNumber: 1,
    ),
  ];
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
              const Expanded(
                child: Align(
                  alignment: Alignment.topLeft,
                  child: SizedBox(width: 360, child: UpNextTab()),
                ),
              ),
            ],
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return bridge;
}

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
  testWidgets('a drop outside Play next appends to the user section', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpPane(tester, drag: _tracks);

    await _dragOnto(tester, find.textContaining('Next from'));

    expect(_calls(bridge, 'addToQueue').single.argument, <String>[
      '/music/one.flac',
      '/music/two.flac',
    ]);
    expect(_calls(bridge, 'moveInQueue'), isEmpty);
  });

  testWidgets('a drop on a Play next row inserts at that row', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpPane(tester, drag: _tracks);

    await _dragOnto(tester, find.text('User 1'));

    expect(_calls(bridge, 'addToQueue'), hasLength(1));
    final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
    expect(moves, hasLength(2));
    expect(moves.first.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 2,
      'toSection': 'playNext',
      'toIndex': 0,
    });
  });

  testWidgets('the Play next header drops after the playing user row', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpPane(
      tester,
      drag: _tracks,
      snapshot: _playNextCurrentSnapshot(),
      playNextTracks: 3,
    );

    await _dragOnto(tester, find.textContaining('Play next'));

    final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
    expect(moves, isNotEmpty);
    expect(moves.first.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 3,
      'toSection': 'playNext',
      'toIndex': 2,
    });
  });

  testWidgets('a source current shifts the drop past the dropped prefix', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpPane(
      tester,
      drag: _tracks,
      snapshot: _playedPrefixSnapshot(),
      playNextTracks: 3,
    );

    await _dragOnto(tester, find.textContaining('Play next'));

    final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
    expect(moves, isNotEmpty);
    expect(moves.first.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 1,
      'toSection': 'playNext',
      'toIndex': 0,
    });
  });

  testWidgets('an album dropped on the pane resolves and enqueues it', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _pumpPane(tester, drag: _album);

    await _dragOnto(tester, find.textContaining('Next from'));

    expect(_calls(bridge, 'tracksPage'), hasLength(1));
    expect(_calls(bridge, 'addToQueue').single.argument, <String>[
      '/music/one.flac',
      '/music/two.flac',
    ]);
  });
}
