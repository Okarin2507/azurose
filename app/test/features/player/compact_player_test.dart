/// WP6.5/WP6.10 compact player: CompactMiniPlayer (floating rounded tonal
/// card, bottom progress ValueListenableBuilder, heart threshold, Bit-perfect/
/// Direct suffix, gestures)
/// and the Compose-aligned FullPlayerPage compact route (tonal no-blur surface,
/// back arrow/swipe-down close, four tabs, O4 audio sheet).
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/player/presentation/layouts/compact_player_surface.dart';
import 'package:azurose/features/player/presentation/widgets/bar/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_backdrop.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/bar/mini_player.dart';
import 'package:azurose/features/player/presentation/widgets/bar/stream_spec_chip.dart';
import 'package:azurose/features/player/presentation/widgets/bar/volume_controls.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const QueueState _queue = QueueState(
  revision: 1,
  playNextLen: 1,
  sourceLen: 3,
  playNextPos: 0,
  shuffle: false,
  repeat: RepeatMode.off,
  canNext: true,
  canPrevious: true,
  sourceTitle: 'Album',
  sourceCursor: 0,
  upcomingSourceStart: 1,
  currentRef: QueueRef(section: QueueSection.source, index: 0),
);

const Track _track = Track(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
  codec: 'FLAC',
  sampleRate: 96000,
  bitsPerSample: 24,
  bitrateKbps: 2304,
);

DirectStatus _direct(BitPerfect kind) => DirectStatus(
  audioDevice: 'hw:1',
  bitPerfectStatus: kind == BitPerfect.perfect
      ? 'Bit-perfect · 96 kHz · 24-bit · S32_LE'
      : 'Direct · 44.1 kHz · decoded straight to the card (S16_LE)',
  bitPerfectKind: kind,
  directActive: true,
  directVolumeHint: '',
  audioPath: const AudioPath(
    output: AudioFormat(format: 'S32_LE', rate: 96000, channels: 2),
  ),
);

AppSnapshot _playing({
  BitPerfect kind = BitPerfect.inactive,
  DirectStatus? direct,
  double positionS = 60,
}) => testSnapshot(
  current: _track,
  playing: true,
  positionS: positionS,
  durationS: 240,
  queue: _queue,
  audio: AudioState(
    volume: 0.8,
    muted: false,
    isDirect: direct?.directActive ?? false,
    bitPerfectKind: kind,
  ),
  platform: PlatformState(directStatus: direct),
);

Future<FakeBridge> _pump(
  WidgetTester tester, {
  Size size = const Size(390, 844),
  AppSnapshot? snapshot,
}) => pumpApp(
  tester,
  size: size,
  snapshot: snapshot ?? _playing(),
  albums: const <AlbumSummary>[
    AlbumSummary(
      key: 'Album\u001FArtist',
      name: 'Album',
      artist: 'Artist',
      year: 2024,
      trackCount: 1,
      durationS: 240,
    ),
  ],
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  group('CompactMiniPlayer', () {
    testWidgets(
      'floating tonal card sits above the bar with a bottom progress line',
      (WidgetTester tester) async {
        await _pump(tester);
        final Finder mini = find.byType(CompactMiniPlayer);
        expect(mini, findsOneWidget);
        // 48 dp row (48 dp cover / buttons) + 8+8 row padding + 3 dp
        // progress + 6+6 outer gap (Compose MiniBar.kt).
        expect(tester.getSize(mini).height, closeTo(79, 0.5));
        expect(
          tester.getRect(mini).bottom,
          closeTo(tester.getRect(find.byType(NavigationBar)).top, 0.5),
        );
        final ColorScheme scheme = Theme.of(tester.element(mini)).colorScheme;
        final Material card = tester.widget<Material>(
          find.descendant(of: mini, matching: find.byType(Material)).first,
        );
        expect(card.color, scheme.surfaceContainerHigh);
        expect(
          (card.shape! as RoundedRectangleBorder).borderRadius,
          BorderRadius.circular(16),
        );

        // The progress line lives at the card's bottom edge and listens to the notifier.
        final Finder progress = find.descendant(
          of: mini,
          matching: find.byType(LinearProgressIndicator),
        );
        expect(progress, findsOneWidget);
        expect(
          find.descendant(
            of: mini,
            matching: find.byType(ValueListenableBuilder<double>),
          ),
          findsOneWidget,
        );
        expect(
          tester.getRect(progress).bottom,
          closeTo(tester.getRect(mini).bottom - 6, 0.5),
        );
        expect(tester.widget<LinearProgressIndicator>(progress).value, 0.25);

        containerOf(tester).read(playbackPositionProvider).value = 120;
        await tester.pump();
        expect(
          tester.widget<LinearProgressIndicator>(progress).value,
          closeTo(0.5, 0.001),
        );
        expect(tester.takeException(), isNull);
      },
    );

    testWidgets('heart shows at 390 dp and is hidden below 360 dp', (
      WidgetTester tester,
    ) async {
      final FakeBridge wide = await _pump(tester);
      final Finder wideHeart = find.descendant(
        of: find.byType(CompactMiniPlayer),
        matching: find.byTooltip('Add to favorites'),
      );
      expect(wideHeart, findsOneWidget);
      await tester.tap(wideHeart);
      await tester.pumpAndSettle();
      expect(_calls(wide, 'toggleLikeTracks').single.argument, <String>[
        '/music/one.flac',
      ]);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpAndSettle();
      await _pump(tester, size: const Size(350, 800));
      expect(
        find.descendant(
          of: find.byType(CompactMiniPlayer),
          matching: find.byTooltip('Add to favorites'),
        ),
        findsNothing,
      );
      expect(
        find.descendant(
          of: find.byType(CompactMiniPlayer),
          matching: find.byIcon(AzuroseIcons.favorite),
        ),
        findsNothing,
      );
      expect(tester.takeException(), isNull);
    });

    testWidgets('appends Bit-perfect for Perfect and Direct for Direct', (
      WidgetTester tester,
    ) async {
      await _pump(
        tester,
        snapshot: _playing(
          kind: BitPerfect.perfect,
          direct: _direct(BitPerfect.perfect),
        ),
      );
      expect(find.text('Artist · Bit-perfect'), findsOneWidget);
      expect(find.textContaining('Artist · Direct'), findsNothing);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpAndSettle();
      await _pump(
        tester,
        snapshot: _playing(
          kind: BitPerfect.direct,
          direct: _direct(BitPerfect.direct),
        ),
      );
      expect(find.text('Artist · Direct'), findsOneWidget);
      expect(find.textContaining('Bit-perfect'), findsNothing);

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pumpAndSettle();
      await _pump(
        tester,
        snapshot: _playing(
          kind: BitPerfect.notPerfect,
          direct: _direct(BitPerfect.notPerfect),
        ),
      );
      expect(
        find.descendant(
          of: find.byType(CompactMiniPlayer),
          matching: find.text('Artist'),
        ),
        findsOneWidget,
      );
      expect(find.textContaining('Bit-perfect'), findsNothing);
      expect(find.textContaining('· Direct'), findsNothing);
    });

    testWidgets('swipe left/right skips; tap and swipe up open the player', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pump(tester);
      final Finder mini = find.byType(CompactMiniPlayer);

      await tester.fling(find.text('One'), const Offset(-300, 0), 1000);
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'next'), hasLength(1));

      await tester.fling(find.text('One'), const Offset(300, 0), 1000);
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'previous'), hasLength(1));

      await tester.fling(find.text('One'), const Offset(0, -300), 1000);
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsOneWidget);
      await _systemBack(tester);

      await tester.tap(find.text('One'));
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsOneWidget);
      expect(mini, findsNothing);
      await _systemBack(tester);
      expect(find.byType(FullPlayerPage), findsNothing);
      expect(mini, findsOneWidget);
    });
  });

  group('FullPlayerPage compact (Compose NowPlaying alignment)', () {
    testWidgets('tonal backdrop (no blur), header actions and tabs', (
      WidgetTester tester,
    ) async {
      await _pump(tester);
      containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();

      expect(find.byType(FullPlayerPage), findsOneWidget);
      expect(find.byType(CompactPlayerSurface), findsOneWidget);
      final Finder page = find.byType(FullPlayerPage);
      expect(
        find.descendant(of: page, matching: find.byType(FullPlayerBackdrop)),
        findsOneWidget,
      );
      expect(
        find.descendant(of: page, matching: find.byType(ImageFiltered)),
        findsNothing,
      );
      expect(
        find.descendant(of: page, matching: find.byType(BackdropFilter)),
        findsNothing,
      );
      for (final String tab in <String>['Playing', 'Up next', 'Lyrics']) {
        expect(find.text(tab), findsOneWidget, reason: tab);
      }
      final Finder audioButton = find.descendant(
        of: find.byType(AppBar),
        matching: find.byTooltip('Audio'),
      );
      expect(audioButton, findsOneWidget);
      expect(
        find.descendant(
          of: audioButton,
          matching: find.byIcon(AzuroseIcons.volumeUp),
        ),
        findsOneWidget,
      );
      // Redundant Add-to-playlist button is removed from the header (lives in ⋮).
      expect(find.byTooltip('Add to playlist…'), findsNothing);
      expect(find.byTooltip('More options'), findsOneWidget);
      expect(find.byTooltip('Add to favorites'), findsOneWidget);
      // Volume, output badge and stream spec moved into the AudioPanel sheet.
      expect(find.byType(VolumeControls), findsNothing);
      expect(find.text('Shared output'), findsNothing);
      expect(find.byType(StreamSpecChip), findsNothing);
      expect(find.text('One'), findsWidgets);
      expect(find.text('Artist'), findsOneWidget);
      expect(find.text('Album'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets(
      'overflow menu omits redundant full-player actions and offers YTM quality for streams',
      (WidgetTester tester) async {
        const Track ytmTrack = Track(
          key: 'ytm:dQw4w9WgXcQ',
          title: 'Never Gonna Give You Up',
          artist: 'Rick Astley',
          album: 'Whenever You Need Somebody',
          durationS: 213,
          isLocal: false,
        );
        final FakeBridge bridge = await _pump(
          tester,
          snapshot: testSnapshot(
            current: ytmTrack,
            playing: true,
            positionS: 30,
            durationS: 213,
            queue: _queue,
            ytmVideo: const YtmVideoInfo(
              key: 'ytm:dQw4w9WgXcQ',
              available: true,
            ),
          ),
        );
        containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
        await tester.pumpAndSettle();

        await tester.tap(find.byTooltip('More options'));
        await tester.pumpAndSettle();

        expect(find.text('Play'), findsNothing);
        expect(find.text('Play next'), findsNothing);
        expect(find.text('Add to queue'), findsNothing);
        expect(find.text('Add to favorites'), findsNothing);
        expect(find.text('Audio quality · High'), findsOneWidget);
        expect(find.text('Music video max height · 1080p'), findsOneWidget);

        await tester.tap(find.text('Audio quality · High'));
        await tester.pumpAndSettle();
        await tester.tap(find.text('Normal'));
        await tester.pumpAndSettle();

        final BridgeCall saved = _calls(bridge, 'saveSettings').single;
        expect((saved.argument! as AppSettings).ytmQuality, YtmQuality.normal);
      },
    );

    testWidgets(
      'switching Playing, Up next and Lyrics keeps stage and tab sizes fixed',
      (WidgetTester tester) async {
        await _pump(tester);
        containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
        await tester.pumpAndSettle();

        final Finder tabs = find.byType(SegmentedButton<FullPlayerTab>);
        final Rect tabsPlaying = tester.getRect(tabs);

        await tester.tap(find.text('Up next'));
        await tester.pumpAndSettle();
        final Rect tabsUpNext = tester.getRect(tabs);
        expect(tabsUpNext, equals(tabsPlaying));

        await tester.tap(find.text('Lyrics'));
        await tester.pumpAndSettle();
        final Rect tabsLyrics = tester.getRect(tabs);
        expect(tabsLyrics, equals(tabsPlaying));
      },
    );

    testWidgets('chevron down and cover swipe-down close the route', (
      WidgetTester tester,
    ) async {
      await _pump(tester);
      containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      await tester.tap(
        find.descendant(
          of: find.byType(AppBar),
          matching: find.byIcon(AzuroseIcons.keyboardArrowDown),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsNothing);

      containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      await tester.fling(
        find.byType(FullPlayerCover),
        const Offset(0, 400),
        900,
      );
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsNothing);
    });

    testWidgets(
      'header volume button opens the O4 audio sheet with volume, output and track spec (T5)',
      (WidgetTester tester) async {
        final FakeBridge bridge = await _pump(tester);
        containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
        await tester.pumpAndSettle();

        expect(find.text('Shared output'), findsNothing);
        await tester.tap(find.byTooltip('Audio'));
        await tester.pumpAndSettle();
        expect(find.byType(AudioPanel), findsOneWidget);
        expect(find.text('Volume'), findsOneWidget);
        expect(
          find.descendant(
            of: find.byType(AudioPanel),
            matching: find.byType(VolumeControls),
          ),
          findsOneWidget,
        );
        expect(find.text('Shared output'), findsOneWidget);
        expect(find.textContaining('FLAC'), findsOneWidget);
        expect(find.byTooltip('Refresh devices'), findsOneWidget);
        expect(find.text('Bit-perfect status'), findsNothing);
        expect(find.text('The output is shared'), findsNothing);
        expect(find.text('Equalizer'), findsOneWidget);
        expect(find.text('ReplayGain'), findsOneWidget);
        expect(find.text('Crossfade'), findsOneWidget);
        expect(find.text('Open the equalizer'), findsOneWidget);
        expect(find.text('Audio settings'), findsNothing);

        final Finder eqSwitch = find.byType(SwitchListTile).first;
        expect(tester.widget<SwitchListTile>(eqSwitch).title, isA<Text>());
        expect(find.text('Profile: FLAT'), findsOneWidget);
        await tester.ensureVisible(eqSwitch);
        await tester.pumpAndSettle();
        await tester.tap(eqSwitch);
        await tester.pumpAndSettle();
        expect(_calls(bridge, 'setEqEnabled'), isNotEmpty);
      },
    );

    testWidgets('direct output disables the panel equalizer switch (D-28)', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pump(
        tester,
        snapshot: _playing(
          kind: BitPerfect.direct,
          direct: _direct(BitPerfect.direct),
        ),
      );
      bridge.peqCurrent = const PeqProfile(
        name: 'Harman',
        preamp: 0,
        autoPreamp: true,
        effectivePreamp: 0,
        bands: <PeqBand>[],
      );
      containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      await tester.tap(find.byTooltip('Audio'));
      await tester.pumpAndSettle();

      expect(find.byType(AudioPanel), findsOneWidget);
      expect(find.text('Profile: Harman'), findsOneWidget);
      expect(
        find.textContaining(
          'Direct output plays the signal unchanged, so equalizer edits have no effect.',
        ),
        findsOneWidget,
      );
      final Finder eqSwitch = find.byType(SwitchListTile).first;
      expect(tester.widget<SwitchListTile>(eqSwitch).onChanged, isNull);
      await tester.tap(eqSwitch, warnIfMissed: false);
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'setEqEnabled'), isEmpty);
    });

    testWidgets('Up next and Audio views keep persistent transport controls', (
      WidgetTester tester,
    ) async {
      await _pump(tester);
      containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();

      await tester.tap(find.text('Up next'));
      await tester.pumpAndSettle();
      expect(find.byType(Slider), findsOneWidget);
      expect(find.text('Up next'), findsWidgets);

      containerOf(tester)
          .read(fullPlayerProvider.notifier)
          .selectTab(FullPlayerTab.audio);
      await tester.pumpAndSettle();
      expect(find.text('Volume'), findsOneWidget);
      expect(find.text('Shared output'), findsOneWidget);
      expect(
        containerOf(tester).read(fullPlayerProvider).tab,
        FullPlayerTab.audio,
      );
      expect(find.byType(FullPlayerCover), findsNothing);
    });

    testWidgets(
      'dragging the cover slowly past 120 dp dismisses; short drag settles back',
      (WidgetTester tester) async {
        await _pump(tester);
        containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
        await tester.pumpAndSettle();

        final double startDy = tester
            .getTopLeft(find.byType(FullPlayerCover))
            .dy;
        final TestGesture shortDrag = await tester.startGesture(
          tester.getCenter(find.byType(FullPlayerCover)),
        );
        await shortDrag.moveBy(const Offset(0, 25));
        await tester.pump();
        await shortDrag.moveBy(const Offset(0, 60));
        await tester.pump();
        final double midDy = tester.getTopLeft(find.byType(FullPlayerCover)).dy;
        expect(midDy, greaterThan(startDy));
        await shortDrag.up();
        await tester.pumpAndSettle();
        expect(find.byType(FullPlayerPage), findsOneWidget);
        expect(
          tester.getTopLeft(find.byType(FullPlayerCover)).dy,
          lessThan(midDy),
        );

        final TestGesture slowDismiss = await tester.startGesture(
          tester.getCenter(find.byType(FullPlayerCover)),
        );
        await slowDismiss.moveBy(const Offset(0, 25));
        await tester.pump();
        await slowDismiss.moveBy(const Offset(0, 160));
        await tester.pump();
        await slowDismiss.up();
        await tester.pumpAndSettle();
        expect(find.byType(FullPlayerPage), findsNothing);
      },
    );
  });
}

Future<void> _systemBack(WidgetTester tester) async {
  await tester.binding.handlePopRoute();
  await tester.pumpAndSettle();
}
