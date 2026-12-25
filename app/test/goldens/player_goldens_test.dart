/// Player-bar and supporting-pane goldens (WP4.5/WP5.4): the desktop bar
/// playing and paused, and the "Up next | Lyrics" pane open on each tab, at
/// 1440×900. The compact mini player is covered by `shell/shell_compact.png`.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/mini_player_mode_controller.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/golden_harness.dart';
import '../support/pump_app.dart';

Future<GoldenApp> _pumpBar(WidgetTester tester, {required bool playing}) async {
  final GoldenApp app = await pumpGoldenApp(
    tester,
    size: largeSize,
    snapshot: playing ? goldenPlayingSnapshot() : goldenPausedSnapshot(),
    albums: goldenAlbums,
    albumTracks: goldenAlbumTracks,
  );
  containerOf(tester)
      .read(routerProvider)
      .go(LibraryRoutes.album(goldenAlbums.first.key));
  await tester.pumpAndSettle();
  return app;
}

Track _goldenTrack(String key, String title, double seconds) => Track(
  key: key,
  title: title,
  artist: 'The Lanterns',
  album: 'Afterglow',
  durationS: seconds,
);

/// The pane snapshot: source track 1 of 6 playing at 15s, two user tracks.
AppSnapshot _paneSnapshot() => testSnapshot(
  current: _goldenTrack(
    '/music/afterglow/01-first-light.flac',
    'First Light',
    232,
  ),
  playing: true,
  positionS: 15,
  durationS: 232,
  libraryGeneration: 1,
  albumCount: goldenAlbums.length,
  queue: const QueueState(
    revision: 1,
    playNextLen: 2,
    sourceLen: 6,
    playNextPos: 0,
    shuffle: false,
    repeat: RepeatMode.off,
    canNext: true,
    canPrevious: false,
    sourceTitle: 'Afterglow',
    sourceCursor: 0,
    upcomingSourceStart: 1,
    currentRef: QueueRef(section: QueueSection.source, index: 0),
  ),
);

Future<GoldenApp> _pumpPane(WidgetTester tester) async {
  final GoldenApp app = await pumpGoldenApp(
    tester,
    size: largeSize,
    snapshot: _paneSnapshot(),
    albums: goldenAlbums,
    albumTracks: goldenAlbumTracks,
  );
  app.bridge.playNextQueueTracks = <Track>[
    _goldenTrack('/music/user-one.flac', 'User One', 180),
    _goldenTrack('/music/user-two.flac', 'User Two', 195),
  ];
  app.bridge.sourceQueueTracks = <Track>[
    _goldenTrack('/music/afterglow/01-first-light.flac', 'First Light', 232),
    _goldenTrack('/music/afterglow/02-second-son.flac', 'Second Son', 201),
    _goldenTrack('/music/afterglow/03-brightwater.flac', 'Brightwater', 214),
    _goldenTrack('/music/afterglow/04-hollow-road.flac', 'Hollow Road', 187),
    _goldenTrack('/music/afterglow/05-ember-days.flac', 'Ember Days', 176),
    _goldenTrack('/music/afterglow/06-last-train.flac', 'Last Train', 243),
  ];
  app.bridge.currentLyricsDoc = const LyricsDoc(
    lines: <LyricLine>[
      LyricLine(seconds: 0, text: 'We were lanterns on the water'),
      LyricLine(seconds: 10, text: 'Burning steady through the night'),
      LyricLine(seconds: 20, text: 'Every harbour called us homeward'),
      LyricLine(seconds: 30, text: 'Every lighthouse kept us bright'),
    ],
    isSynced: true,
    source: 'LRC',
  );
  return app;
}

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('player bar playing, album detail 1440x900', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await _pumpBar(tester, playing: true);

    await app.expectGolden(tester, 'player/player_bar_playing.png');
  });

  testWidgets('player bar paused, album detail 1440x900', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await _pumpBar(tester, playing: false);

    await app.expectGolden(tester, 'player/player_bar_paused.png');
  });

  testWidgets('up next pane, library 1440x900', (WidgetTester tester) async {
    final GoldenApp app = await _pumpPane(tester);
    containerOf(tester)
        .read(supportingPaneProvider.notifier)
        .toggle(SupportingPaneTab.upNext);
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'player/up_next_pane.png');
  });

  testWidgets('lyrics pane, library 1440x900', (WidgetTester tester) async {
    final GoldenApp app = await _pumpPane(tester);
    containerOf(tester)
        .read(supportingPaneProvider.notifier)
        .toggle(SupportingPaneTab.lyrics);
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'player/lyrics_pane.png');
  });

  testWidgets('fullscreen layer, library 1440x900', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await _pumpPane(tester);
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'player/full_player_wide.png');
  });

  testWidgets('fullscreen route, compact 400x800', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
      albumTracks: goldenAlbumTracks,
    );
    containerOf(tester).read(routerProvider).go(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'player/full_player_compact.png');
  });

  testWidgets('desktop mini player 400x122', (WidgetTester tester) async {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      const MethodChannel('azurose/window'),
      (MethodCall call) async => call.method == 'enterMiniMode' ? true : null,
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        const MethodChannel('azurose/window'),
        null,
      ),
    );
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: largeSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
      albumTracks: goldenAlbumTracks,
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
    await tester.pumpAndSettle();
    await containerOf(tester).read(miniPlayerModeProvider.notifier).enter();
    await tester.pumpAndSettle();
    tester.view.physicalSize = const Size(400, 122);
    await tester.pumpAndSettle();

    await app.expectGolden(tester, 'player/mini_player.png');
  });
}
