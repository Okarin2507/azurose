/// DesktopPlayerBar WP-DESK-1 polish: 94 dp height, 48 dp play button,
/// volume slider geometry (96/80 dp, visible from 1140 dp), volume tooltip
/// and mouse-wheel volume adjustments.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/presentation/widgets/bar/desktop_player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_bar.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/gestures.dart';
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

AppSnapshot _playing({double volume = 0.8}) => testSnapshot(
  current: testTrack,
  playing: true,
  durationS: 240,
  queue: _queue,
  audio: AudioState(
    volume: volume,
    muted: false,
    isDirect: false,
    bitPerfectKind: BitPerfect.inactive,
  ),
);

Finder _bar(Finder matching) =>
    find.descendant(of: find.byType(DesktopPlayerBar), matching: matching);

void main() {
  testWidgets(
    'bar is 94 dp with a 48 dp bare play button and icon-only active toggles',
    (WidgetTester tester) async {
      await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: testSnapshot(
          current: testTrack,
          playing: true,
          durationS: 240,
          queue: const QueueState(
            revision: 1,
            playNextLen: 0,
            sourceLen: 3,
            playNextPos: 0,
            shuffle: true,
            repeat: RepeatMode.all,
            canNext: true,
            canPrevious: true,
          ),
          audio: const AudioState(
            volume: 0.8,
            muted: false,
            isDirect: false,
            bitPerfectKind: BitPerfect.inactive,
          ),
        ),
      );

      expect(tester.getSize(find.byType(DesktopPlayerBar)).height, 94);
      expect(PlayerBar.barHeight, 94);
      final Finder playBtn = find.ancestor(
        of: _bar(find.byIcon(AzuroseIcons.pause)),
        matching: find.byType(IconButton),
      );
      expect(tester.getSize(playBtn), const Size(48, 48));
      final IconButton playWidget = tester.widget<IconButton>(playBtn);
      expect(
        playWidget.style?.backgroundColor?.resolve(const <WidgetState>{}),
        Colors.transparent,
      );
      final IconButton repeatWidget = tester.widget<IconButton>(
        find.ancestor(
          of: _bar(find.byIcon(AzuroseIcons.repeat)),
          matching: find.byType(IconButton),
        ),
      );
      expect(
        repeatWidget.style?.backgroundColor?.resolve(const <WidgetState>{}),
        Colors.transparent,
      );
    },
  );

  testWidgets(
    'wide volume slider is 96 dp and carries the percentage tooltip',
    (WidgetTester tester) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());

      final Finder sliders = _bar(find.byType(Slider));
      expect(sliders, findsNWidgets(2));
      final Size volumeSize = tester.getSize(sliders.at(1));
      expect(volumeSize.width, inInclusiveRange(94, 98));
      expect(find.byTooltip('Volume 80%'), findsOneWidget);
    },
  );

  testWidgets(
    'condensed volume slider is 80 dp from 1140 dp and hidden below it',
    (WidgetTester tester) async {
      await pumpApp(tester, size: const Size(1140, 900), snapshot: _playing());
      final Finder sliders = _bar(find.byType(Slider));
      expect(sliders, findsNWidgets(2));
      expect(tester.getSize(sliders.at(1)).width, inInclusiveRange(78, 82));
      expect(find.byTooltip('Volume 80%'), findsOneWidget);

      await pumpApp(tester, size: const Size(1139, 900), snapshot: _playing());
      expect(_bar(find.byType(Slider)), findsOneWidget);
      expect(find.byTooltip('Volume 80%'), findsNothing);
    },
  );

  testWidgets('mouse wheel over the volume cluster adjusts by 5 percent', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    final Finder volumeSlider = _bar(find.byType(Slider)).at(1);
    final Offset sliderCenter = tester.getCenter(volumeSlider);
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: sliderCenter,
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.pump();
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: sliderCenter,
        scrollDelta: const Offset(0, 120),
      ),
    );
    await tester.pump();

    final List<BridgeCall> calls = bridge.calls
        .where((BridgeCall call) => call.name == 'setVolume')
        .toList();
    expect(calls, hasLength(2));
    expect(calls[0].argument as double, closeTo(0.85, 0.0001));
    expect(calls[1].argument as double, closeTo(0.75, 0.0001));

    // The wheel also works over the mute button beside the slider.
    await tester.sendEventToBinding(
      PointerScrollEvent(
        position: tester.getCenter(_bar(find.byIcon(AzuroseIcons.volumeUp))),
        scrollDelta: const Offset(0, -120),
      ),
    );
    await tester.pump();
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'setVolume'),
      hasLength(3),
    );
  });

  testWidgets(
    'wide right cluster omits Lyrics button and keeps clean divider spacing',
    (WidgetTester tester) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());

      expect(_bar(find.byIcon(AzuroseIcons.lyrics)), findsNothing);
      expect(_bar(find.byIcon(AzuroseIcons.playlistAdd)), findsOneWidget);
      expect(_bar(find.byIcon(AzuroseIcons.queueMusic)), findsOneWidget);
      expect(_bar(find.byIcon(AzuroseIcons.tune)), findsOneWidget);
      expect(_bar(find.byIcon(AzuroseIcons.openInFull)), findsOneWidget);

      // Volume slider right edge should stay well clear of the Add to playlist button.
      final Rect volumeRect = tester.getRect(_bar(find.byType(Slider)).at(1));
      final Rect addPlRect = tester.getRect(
        _bar(find.byIcon(AzuroseIcons.playlistAdd)),
      );
      expect(addPlRect.left - volumeRect.right, greaterThanOrEqualTo(24));
    },
  );
}
