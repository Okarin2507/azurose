/// The player bar: the seek slider's drag discipline (a position tick must
/// never move a thumb the user is dragging), the WP5.1 transport and output
/// chip, the cover lookup and the compact mini player.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/presentation/widgets/bar/desktop_player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_bar.dart';
import 'package:azurose/features/player/presentation/widgets/bar/player_overflow_menu.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:azurose_ui/widgets/cover_image.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/golden_harness.dart';
import '../../support/pump_app.dart';

/// A queue where next and previous are both available.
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

/// A Direct status with the given verdict, path and verdict text.
DirectStatus _directStatus({
  required BitPerfect kind,
  required String status,
  String format = 'S32_LE',
  int rate = 96000,
}) => DirectStatus(
  audioDevice: 'hw:1',
  bitPerfectStatus: status,
  bitPerfectKind: kind,
  directActive: kind != BitPerfect.inactive,
  directVolumeHint: '',
  audioPath: AudioPath(
    output: AudioFormat(format: format, rate: rate, channels: 2),
  ),
);

Future<FakeBridge> _pumpBar(
  WidgetTester tester, {
  Size size = const Size(1440, 900),
  DirectStatus? directStatus,
  BitPerfect audioKind = BitPerfect.inactive,
}) => pumpApp(
  tester,
  size: size,
  snapshot: testSnapshot(
    current: testTrack,
    playing: true,
    durationS: 240,
    queue: _queue,
    audio: AudioState(
      volume: 0.8,
      muted: false,
      isDirect: directStatus?.directActive ?? false,
      bitPerfectKind: audioKind,
    ),
    platform: PlatformState(directStatus: directStatus),
  ),
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

/// WP5.19b: the output chip left the bar for the full player, so the
/// chip-state tests open the layer (F) and read it in the head block.
Future<void> _openLayer(WidgetTester tester) async {
  await tester.sendKeyDownEvent(LogicalKeyboardKey.keyF);
  await tester.sendKeyUpEvent(LogicalKeyboardKey.keyF);
  await tester.pumpAndSettle();
}

void main() {
  // The bar is a text-driven layout (labels and the output chip); Ahem inflates
  // every glyph and would measure a different row than the real fonts (§7.3).
  setUpAll(loadGoldenFonts);

  testWidgets('a position past the duration is clamped to the slider end', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    bridge.emit(const ProjectionEvent(seq: 2, positionS: 300));
    await tester.pump();
    await tester.pump();

    expect(tester.widget<Slider>(slider).value, 240);
  });

  testWidgets('a drag is clamped and dropped when the duration changes', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    tester.widget<Slider>(slider).onChanged!(999);
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 240);

    // A shorter track: the old drag value would point past the new end if it survived.
    bridge.emit(const ProjectionEvent(seq: 2, durationS: 120));
    await tester.pump();
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 0);
  });

  testWidgets('a new track drops the drag value', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    tester.widget<Slider>(slider).onChanged!(120);
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 120);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        currentChanged: true,
        current: Track(
          key: '/music/two.flac',
          title: 'Two',
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
        ),
      ),
    );
    await tester.pump();
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, 0);
  });

  testWidgets('the seek bar keeps focus across a track change', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);
    // Stand in for a user who tabbed to the slider: focus the node it exposes.
    final Finder sliderFocus = find.descendant(
      of: slider,
      matching: find.byType(FocusableActionDetector),
    );
    final FocusNode focus = tester
        .widget<FocusableActionDetector>(sliderFocus)
        .focusNode!;
    focus.requestFocus();
    await tester.pump();
    expect(FocusManager.instance.primaryFocus, same(focus));

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        currentChanged: true,
        current: Track(
          key: '/music/two.flac',
          title: 'Two',
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
        ),
      ),
    );
    await tester.pump();
    await tester.pump();

    expect(
      FocusManager.instance.primaryFocus,
      same(focus),
      reason: 'the same slider keeps the keyboard focus after a track change',
    );
    expect(focus.hasFocus, isTrue);
  });

  testWidgets('a zero duration disables the slider and clamps its labels', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 0),
    );
    final Slider slider = tester.widget<Slider>(find.byType(Slider));

    expect(slider.value, 0);
    expect(slider.max, 1);
    expect(slider.onChanged, isNull);
    expect(slider.onChangeStart, isNull);
    expect(slider.onChangeEnd, isNull);
  });

  testWidgets('a release past the end seeks to the duration, never beyond', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);

    tester.widget<Slider>(slider).onChangeEnd!(999);
    await tester.pump();

    final List<BridgeCall> seeks = bridge.calls
        .where((BridgeCall call) => call.name == 'seek')
        .toList(growable: false);
    expect(seeks, hasLength(1));
    expect(seeks.single.argument, 240);
  });

  testWidgets('a position tick does not move the seek thumb during a drag', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );
    final Finder slider = find.byType(Slider);
    final Rect rect = tester.getRect(slider);

    final TestGesture gesture = await tester.startGesture(
      Offset(rect.left + 24, rect.center.dy),
    );
    await gesture.moveTo(Offset(rect.center.dx, rect.center.dy));
    await tester.pump();
    final double dragValue = tester.widget<Slider>(slider).value;
    expect(dragValue, greaterThan(0));

    bridge.emit(const ProjectionEvent(seq: 2, positionS: 200));
    await tester.pump();
    expect(
      tester.widget<Slider>(slider).value,
      dragValue,
      reason: 'the tick must not fight the pointer',
    );

    await gesture.up();
    await tester.pumpAndSettle();

    final List<BridgeCall> seeks = bridge.calls
        .where((BridgeCall call) => call.name == 'seek')
        .toList(growable: false);
    expect(seeks, hasLength(1), reason: 'release seeks once');

    // After the drag the notifier owns the thumb again.
    bridge.emit(const ProjectionEvent(seq: 3, positionS: 100));
    await tester.pump();
    await tester.pump();
    expect(tester.widget<Slider>(slider).value, closeTo(100, 0.001));
  });

  group('output chip (UX-D6)', () {
    testWidgets('Perfect reads Bit-perfect with the source bits and rate', (
      WidgetTester tester,
    ) async {
      await _pumpBar(
        tester,
        directStatus: _directStatus(
          kind: BitPerfect.perfect,
          status: 'Bit-perfect · 96 kHz · 24-bit · S32_LE',
        ),
        audioKind: BitPerfect.perfect,
      );
      await _openLayer(tester);

      expect(find.byType(OutputChip), findsOneWidget);
      expect(find.text('Bit-perfect · 24/96'), findsOneWidget);
    });

    testWidgets('a lossy direct stream reads Direct, never Bit-perfect', (
      WidgetTester tester,
    ) async {
      await _pumpBar(
        tester,
        directStatus: _directStatus(
          kind: BitPerfect.direct,
          status: 'Direct · 44.1 kHz · decoded straight to the card (S16_LE)',
          format: 'S16_LE',
          rate: 44100,
        ),
        audioKind: BitPerfect.direct,
      );
      await _openLayer(tester);

      expect(find.text('Direct · 16/44.1'), findsOneWidget);
      expect(find.textContaining('Bit-perfect'), findsNothing);
    });

    testWidgets('an altered path reads Not bit-perfect', (
      WidgetTester tester,
    ) async {
      await _pumpBar(
        tester,
        directStatus: _directStatus(
          kind: BitPerfect.notPerfect,
          status: 'Not bit-perfect · EQ is applied',
        ),
        audioKind: BitPerfect.notPerfect,
      );
      await _openLayer(tester);
      expect(find.text('Not bit-perfect'), findsOneWidget);
    });

    testWidgets('the inactive path reads Shared output', (
      WidgetTester tester,
    ) async {
      await _pumpBar(tester, audioKind: BitPerfect.inactive);
      await _openLayer(tester);
      expect(find.text('Shared output'), findsOneWidget);
    });

    testWidgets('no output chip rides the bar any more (WP5.19b)', (
      WidgetTester tester,
    ) async {
      await _pumpBar(tester, audioKind: BitPerfect.inactive);

      expect(find.byType(OutputChip), findsNothing);
      expect(find.text('Shared output'), findsNothing);
      // The tune button is the bar's way into the audio panel instead.
      expect(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byIcon(AzuroseIcons.tune),
        ),
        findsOneWidget,
      );
    });

    test('chipNumbers derives bits and rate with fallbacks', () {
      // No path at all: plain label territory.
      expect(chipNumbers(null, null), isNull);
      // Format-name fallback when the verdict text spells no bit depth.
      final DirectStatus status = _directStatus(
        kind: BitPerfect.direct,
        status: 'Direct',
        format: 's16',
        rate: 44100,
      );
      expect(chipNumbers(status, null), (bits: 16, rate: '44.1'));
      // Stream info supplies the rate when the path reports none.
      const StreamInfo stream = StreamInfo(
        key: 'ytm:x',
        codec: 'opus',
        bitrateKbps: 128,
        sampleRate: 48000,
      );
      expect(chipNumbers(status, stream), (bits: 16, rate: '44.1'));
      expect(formatKhz(352800), '352.8');
      expect(formatKhz(96000), '96');
    });
  });

  group('transport (WP5.1)', () {
    testWidgets('shuffle, repeat, mute and volume reach the bridge', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpBar(tester);

      await tester.tap(find.byIcon(AzuroseIcons.shuffle));
      await tester.pumpAndSettle();
      await tester.tap(find.byIcon(AzuroseIcons.repeat));
      await tester.pumpAndSettle();
      await tester.tap(find.byIcon(AzuroseIcons.volumeUp));
      await tester.pumpAndSettle();

      expect(_calls(bridge, 'toggleShuffle'), hasLength(1));
      expect(_calls(bridge, 'cycleRepeat'), hasLength(1));
      expect(_calls(bridge, 'toggleMute'), hasLength(1));

      // Two sliders in the bar: seek first, volume second (at 1440 wide).
      final Finder sliders = find.descendant(
        of: find.byType(PlayerBar),
        matching: find.byType(Slider),
      );
      expect(sliders, findsNWidgets(2));
      tester.widget<Slider>(sliders.at(1)).onChanged!(0.5);
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'setVolume').single.argument, 0.5);
    });

    testWidgets('previous and next disable at the queue ends', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpBar(tester);
      IconButton buttonFor(IconData icon) => tester.widget<IconButton>(
        find.ancestor(
          of: find.descendant(
            of: find.byType(PlayerBar),
            matching: find.byIcon(icon),
          ),
          matching: find.byType(IconButton),
        ),
      );
      expect(buttonFor(AzuroseIcons.skipNext).onPressed, isNotNull);
      expect(buttonFor(AzuroseIcons.skipPrevious).onPressed, isNotNull);

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          queue: QueueState(
            revision: 2,
            playNextLen: 0,
            sourceLen: 1,
            playNextPos: 0,
            shuffle: false,
            repeat: RepeatMode.off,
            canNext: false,
            canPrevious: false,
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(buttonFor(AzuroseIcons.skipNext).onPressed, isNull);
      expect(buttonFor(AzuroseIcons.skipPrevious).onPressed, isNull);
    });

    testWidgets('medium width condenses transport into the overflow', (
      WidgetTester tester,
    ) async {
      await _pumpBar(tester, size: const Size(800, 900));

      // No shuffle/repeat/volume slider at medium; the seek slider remains.
      // The fullscreen button stays visible (WP5.19b); tune and
      // add-to-playlist fold into the menu with the transport toggles.
      expect(find.byIcon(AzuroseIcons.shuffle), findsNothing);
      expect(find.byIcon(AzuroseIcons.repeat), findsNothing);
      expect(find.byIcon(AzuroseIcons.tune), findsNothing);
      expect(find.byIcon(AzuroseIcons.playlistAdd), findsNothing);
      expect(find.byIcon(AzuroseIcons.openInFull), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byType(Slider),
        ),
        findsOneWidget,
      );
      // The overflow menu carries them instead.
      await tester.tap(find.byIcon(AzuroseIcons.moreVert));
      await tester.pumpAndSettle();
      expect(find.text('Shuffle'), findsOneWidget);
      expect(find.text('Repeat'), findsOneWidget);
      expect(find.text('Audio'), findsOneWidget);
      // At 800 dp the queue button itself is still on the bar, so the
      // menu carries no Queue entry.
      expect(find.text('Up next'), findsNothing);
    });

    testWidgets('r1: at 700 dp Queue folds into the overflow and triggers '
        'onQueuePressed', (WidgetTester tester) async {
      final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
      addTearDown(bridge.dispose);
      tester.view.devicePixelRatio = 1;
      tester.view.physicalSize = const Size(700, 900);
      addTearDown(tester.view.reset);
      final AppSnapshot snapshot = testSnapshot(
        current: testTrack,
        playing: true,
        durationS: 240,
        queue: _queue,
      );
      int queueTaps = 0;
      await tester.pumpWidget(
        ProviderScope(
          overrides: [bridgeProvider.overrideWithValue(bridge)],
          child: MaterialApp(
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            home: Scaffold(
              bottomNavigationBar: DesktopPlayerBar(
                playback: snapshot.playback,
                audio: snapshot.audio,
                platform: snapshot.platform,
                coverPath: null,
                queueActive: false,
                lyricsActive: false,
                onCoverTap: () {},
                onQueuePressed: () => queueTaps++,
                onLyricsPressed: () {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Below 760 dp there is no queue button on the bar itself; the
      // overflow menu is narrow-aware and carries Queue instead.
      expect(find.byIcon(AzuroseIcons.queueMusic), findsNothing);
      final PlayerOverflowMenu menu = tester.widget<PlayerOverflowMenu>(
        find.byType(PlayerOverflowMenu),
      );
      expect(menu.narrow, isTrue);
      expect(menu.onQueue, isNotNull);
      expect(find.text('Up next'), findsNothing);

      await tester.tap(find.byIcon(AzuroseIcons.moreVert));
      await tester.pumpAndSettle();
      expect(find.text('Up next'), findsOneWidget);
      expect(tester.takeException(), isNull);

      await tester.tap(find.text('Up next'));
      await tester.pumpAndSettle();
      expect(queueTaps, 1);
    });
  });

  group('cover lookup (WP5.1)', () {
    testWidgets('the player cover comes from the bridge by track key', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpBar(tester);
      bridge.coverPaths[testTrack.key] = '/covers/one.png';
      // A library generation change (a rescan replaced the cover) clears the
      // cache and re-looks-up the current track.
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          libraryMeta: LibraryMeta(
            generation: 2,
            albumCount: 1,
            trackCount: 1,
            restoredFromBackup: false,
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(_calls(bridge, 'trackCoverPath'), isNotEmpty);
      final CoverImage cover = tester.widget<CoverImage>(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byType(CoverImage),
        ),
      );
      expect(cover.path, '/covers/one.png');
    });

    testWidgets('a stale cover result never flashes for the next track', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpBar(tester);
      bridge.coverPaths[testTrack.key] = '/covers/one.png';
      bridge.coverPaths['/music/two.flac'] = '/covers/two.png';

      const Track two = Track(
        key: '/music/two.flac',
        title: 'Two',
        artist: 'Artist',
        album: 'Album',
        durationS: 240,
      );
      bridge.emit(
        const ProjectionEvent(seq: 2, currentChanged: true, current: two),
      );
      await tester.pumpAndSettle();

      final CoverImage cover = tester.widget<CoverImage>(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byType(CoverImage),
        ),
      );
      expect(cover.path, '/covers/two.png');
    });
  });

  testWidgets('the mini player appends bit-perfect to the artist line', (
    WidgetTester tester,
  ) async {
    await _pumpBar(
      tester,
      size: const Size(400, 800),
      directStatus: _directStatus(
        kind: BitPerfect.perfect,
        status: 'Bit-perfect · 96 kHz · 24-bit · S32_LE',
      ),
      audioKind: BitPerfect.perfect,
    );

    expect(find.text('Artist · Bit-perfect'), findsOneWidget);
    expect(find.text('One'), findsOneWidget);
  });

  group('bar actions (WP5.15b)', () {
    testWidgets('the heart toggles the current track in Favorites', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpBar(tester);

      expect(find.byIcon(AzuroseIcons.favorite), findsOneWidget);
      await tester.tap(find.byIcon(AzuroseIcons.favorite));
      await tester.pumpAndSettle();

      expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
        testTrack.key,
      ], reason: 'the bar heart acts on the loaded track (§9.3)');
    });

    testWidgets('the (+pl) button opens the playlist picker', (
      WidgetTester tester,
    ) async {
      await _pumpBar(tester);

      expect(find.byIcon(AzuroseIcons.playlistAdd), findsOneWidget);
      await tester.tap(find.byIcon(AzuroseIcons.playlistAdd));
      await tester.pumpAndSettle();

      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      expect(
        tester
            .widget<AddToPlaylistPicker>(find.byType(AddToPlaylistPicker))
            .trackKeys,
        <String>[testTrack.key],
      );
    });

    testWidgets('the heart fills in tertiary when liked (WP5.19b)', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await _pumpBar(tester);
      bridge.collectionsResult = CollectionsSnapshot(
        generation: 2,
        liked: <String>[testTrack.key],
        playlists: const <PlaylistData>[],
        smart: const <SmartPlaylistData>[],
      );
      bridge.emit(const ProjectionEvent(seq: 2, collectionsChanged: true));
      await tester.pumpAndSettle();

      final Icon heart = tester.widget<Icon>(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byIcon(AzuroseIcons.favorite),
        ),
      );
      expect(heart.fill, 1);
      expect(
        heart.color,
        Theme.of(tester.element(find.byType(PlayerBar))).colorScheme.tertiary,
      );
    });

    testWidgets('a long title wraps on two lines at 840 dp (WP5.19b)', (
      WidgetTester tester,
    ) async {
      const String longTitle =
          '夜の走り書きみたいな長いタイトル — tiêu đề tiếng Việt rất dài '
          'karaoke full version';
      await pumpApp(
        tester,
        size: const Size(840, 900),
        snapshot: testSnapshot(
          current: const Track(
            key: '/music/long.flac',
            title: longTitle,
            artist: 'Artist',
            album: 'Album',
            durationS: 240,
          ),
          playing: true,
          durationS: 240,
          queue: _queue,
        ),
      );

      final Text title = tester.widget<Text>(find.text(longTitle));
      expect(title.maxLines, 2);
      expect(find.byTooltip(longTitle), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    for (final double width in <double>[840, 1000, 1100, 1200, 1440, 1920]) {
      testWidgets('the bar lays out without overflow at ${width.toInt()} dp', (
        WidgetTester tester,
      ) async {
        // The widest chip text, so the row is measured at its worst case.
        await _pumpBar(
          tester,
          size: Size(width, 900),
          directStatus: _directStatus(
            kind: BitPerfect.perfect,
            status: 'Bit-perfect · 96 kHz · 24-bit · S32_LE',
          ),
          audioKind: BitPerfect.perfect,
        );

        expect(find.byType(DesktopPlayerBar), findsOneWidget);
        expect(find.byIcon(AzuroseIcons.favorite), findsOneWidget);
        // Fullscreen is always directly on the bar (WP5.19b); the
        // add-to-playlist button rides along from 1000 dp up and folds
        // into the overflow menu below it, which only exists there.
        expect(find.byIcon(AzuroseIcons.openInFull), findsOneWidget);
        if (width >= 1000) {
          expect(find.byIcon(AzuroseIcons.playlistAdd), findsOneWidget);
          expect(find.byIcon(AzuroseIcons.moreVert), findsNothing);
        } else {
          expect(find.byIcon(AzuroseIcons.moreVert), findsOneWidget);
        }
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets(
      'heart and add-to-playlist are disabled when no track is loaded',
      (WidgetTester tester) async {
        final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
        addTearDown(bridge.dispose);
        await tester.binding.setSurfaceSize(const Size(1440, 900));
        addTearDown(() => tester.binding.setSurfaceSize(null));
        final AppSnapshot empty = testSnapshot();
        await tester.pumpWidget(
          ProviderScope(
            overrides: [bridgeProvider.overrideWithValue(bridge)],
            child: MaterialApp(
              localizationsDelegates: AppLocalizations.localizationsDelegates,
              supportedLocales: AppLocalizations.supportedLocales,
              home: Scaffold(
                bottomNavigationBar: DesktopPlayerBar(
                  playback: empty.playback,
                  audio: empty.audio,
                  platform: empty.platform,
                  coverPath: null,
                  queueActive: false,
                  lyricsActive: false,
                  onCoverTap: () {},
                  onQueuePressed: () {},
                  onLyricsPressed: () {},
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final IconButton heart = tester.widget<IconButton>(
          find.widgetWithIcon(IconButton, AzuroseIcons.favorite),
        );
        final IconButton addToPlaylist = tester.widget<IconButton>(
          find.widgetWithIcon(IconButton, AzuroseIcons.playlistAdd),
        );
        expect(heart.onPressed, isNull);
        expect(addToPlaylist.onPressed, isNull);
      },
    );
  });
}
