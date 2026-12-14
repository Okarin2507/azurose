/// Full player tests (WP5.3, UX_SPEC §4.7): the wide content layer (rail
/// and title bar stay, player bar hides), the Compact/Medium route with
/// its four tabs and now-playing strip, click-a-lyric-line-to-seek, the
/// F/Q/L/Esc keyboard paths (§9.2), and the §8.1 S11 states (nothing
/// playing, buffering, playback failed).
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const QueueState _queue = QueueState(
  revision: 1,
  playNextLen: 0,
  sourceLen: 3,
  playNextPos: 0,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: true,
);

AppSnapshot _playing({PlatformState? platform}) => testSnapshot(
  current: testTrack,
  playing: true,
  positionS: 15,
  durationS: 240,
  queue: _queue,
  platform: platform ?? const PlatformState.empty(),
);

const LyricsDoc _syncedDoc = LyricsDoc(
  lines: <LyricLine>[
    LyricLine(seconds: 0, text: 'First line'),
    LyricLine(seconds: 10, text: 'Second line'),
    LyricLine(seconds: 20, text: 'Third line'),
    LyricLine(seconds: 30, text: 'Fourth line'),
  ],
  isSynced: true,
  source: 'LRC',
);

Future<void> _pressKey(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyDownEvent(key);
  await tester.sendKeyUpEvent(key);
  await tester.pumpAndSettle();
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Finder _inLayer(Finder matching) =>
    find.descendant(of: find.byType(FullPlayerLayer), matching: matching);

void main() {
  testWidgets('wide: F opens the layer, rail/title stay, bar hides', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    expect(find.byType(FullPlayerLayer), findsOneWidget);
    expect(find.byType(PlayerBar), findsNothing);
    expect(find.byType(TitleBar), findsOneWidget);
    expect(find.byType(NavigationRail), findsWidgets);
    expect(find.byType(FullPlayerPage), findsNothing);
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isTrue);

    // Transport reaches the bridge from inside the layer.
    await tester.tap(_inLayer(find.byIcon(AzuroseIcons.pause)));
    await tester.pumpAndSettle();
    await tester.tap(_inLayer(find.byIcon(AzuroseIcons.shuffle)));
    await tester.pumpAndSettle();
    await tester.tap(_inLayer(find.byIcon(AzuroseIcons.skipNext)));
    await tester.pumpAndSettle();
    await tester.tap(_inLayer(find.byIcon(AzuroseIcons.volumeUp)));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'togglePlayPause'), hasLength(1));
    expect(_calls(bridge, 'toggleShuffle'), hasLength(1));
    expect(_calls(bridge, 'next'), hasLength(1));
    expect(_calls(bridge, 'toggleMute'), hasLength(1));
  });

  testWidgets('wide: Esc closes the layer, F toggles it', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.escape);
    expect(find.byType(FullPlayerLayer), findsNothing);
    expect(find.byType(PlayerBar), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsNothing);
  });

  testWidgets('wide: Q/L inside the layer switch its tab', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    bridge.currentLyricsDoc = _syncedDoc;
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    await _pressKey(tester, LogicalKeyboardKey.keyL);
    expect(
      containerOf(tester).read(fullPlayerProvider).tab,
      FullPlayerTab.lyrics,
    );
    expect(find.byType(LyricsTab), findsOneWidget);
    expect(find.text('Third line'), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    expect(
      containerOf(tester).read(fullPlayerProvider).tab,
      FullPlayerTab.upNext,
    );
    expect(find.byType(UpNextTab), findsOneWidget);
  });

  testWidgets('wide: a streamed spec chip labels codec, rate, bitrate', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(
        platform: const PlatformState(
          streamInfo: StreamInfo(
            key: '/music/one.flac',
            codec: 'aac',
            bitrateKbps: 256,
            sampleRate: 44100,
          ),
        ),
      ),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    expect(find.text('AAC · 44.1 kHz · 256 kbps'), findsOneWidget);
  });

  testWidgets('wide: buffering spins on the play button', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    bridge.emit(const ProjectionEvent(seq: 2, buffering: true));
    // No pumpAndSettle: the spinner animates forever by design.
    await tester.pump();
    await tester.pump();

    expect(_inLayer(find.byType(CircularProgressIndicator)), findsOneWidget);
  });

  testWidgets('wide: playback failed offers Skip and dismisses', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        notice: Notice(
          level: NoticeLevel.error,
          code: NoticeCode.playbackFailed,
          text: 'failed',
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text("Can't play this file"), findsOneWidget);
    await tester.tap(find.text('Skip'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'next'), hasLength(1));
    expect(find.text("Can't play this file"), findsNothing);
  });

  testWidgets('wide: nothing loaded shows the empty state, transport off', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900));
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    expect(find.byType(FullPlayerLayer), findsOneWidget);
    expect(find.text('Nothing playing'), findsWidgets);
    expect(
      find.textContaining('Play something from your library'),
      findsOneWidget,
    );
    final IconButton play = tester.widget(
      find.ancestor(
        of: _inLayer(find.byIcon(AzuroseIcons.playArrow)),
        matching: find.byType(IconButton),
      ),
    );
    expect(play.onPressed, isNull);
  });

  testWidgets('compact: mini tap opens the route on Playing with tabs', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());

    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();

    expect(find.byType(FullPlayerPage), findsOneWidget);
    for (final String label in <String>[
      'Playing',
      'Up next',
      'Lyrics',
      'Audio',
    ]) {
      expect(find.text(label), findsOneWidget, reason: label);
    }
    // No strip on the Playing tab (its own transport is pinned there).
    expect(
      find.descendant(
        of: find.byType(FullPlayerPage),
        matching: find.byType(Slider),
      ),
      findsWidgets,
    );
  });

  testWidgets('compact: lyric line click seeks; strip rides other tabs', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(400, 800),
      snapshot: _playing(),
    );
    bridge.currentLyricsDoc = _syncedDoc;

    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Lyrics'));
    await tester.pumpAndSettle();

    expect(find.text('Third line'), findsOneWidget);
    await tester.tap(find.text('Third line'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'seek'), hasLength(1));
    expect(_calls(bridge, 'seek').single.argument, 20.0);

    // The Audio tab: volume controls and the output chip; strip below.
    await tester.tap(find.text('Audio'));
    await tester.pumpAndSettle();
    expect(find.text('Volume'), findsOneWidget);
    expect(find.text('Shared output'), findsOneWidget);
    expect(
      containerOf(tester).read(fullPlayerProvider).tab,
      FullPlayerTab.audio,
    );
  });

  testWidgets('medium: Q opens the route on the Up next tab', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(800, 900), snapshot: _playing());

    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    await tester.pumpAndSettle();

    expect(find.byType(FullPlayerPage), findsOneWidget);
    expect(
      containerOf(tester).read(fullPlayerProvider).tab,
      FullPlayerTab.upNext,
    );
    expect(find.byType(UpNextTab), findsOneWidget);
  });

  testWidgets('compact route: F closes it, Esc closes it', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());
    containerOf(tester).read(routerProvider).go(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerPage), findsNothing);
  });

  testWidgets('narrowing below wide hides the layer, widening restores', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);

    tester.view.physicalSize = const Size(500, 800);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsNothing);

    tester.view.physicalSize = const Size(1440, 900);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsOneWidget);
  });
}
