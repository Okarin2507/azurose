/// Full player tests (WP5.3, UX_SPEC §4.7): the wide content layer (rail
/// and title bar stay, player bar hides), the Compact/Medium route with
/// its four tabs and now-playing strip, click-a-lyric-line-to-seek, the
/// F/Q/L/Esc keyboard paths (§9.2), and the §8.1 S11 states (nothing
/// playing, buffering, playback failed).
@TestOn('vm')
library;

import 'dart:async';

import 'dart:ui' show ImageFilter;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/player/presentation/widgets/audio_panel.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_cover.dart';
import 'package:azurose/features/player/presentation/widgets/full_player_tabs.dart';
import 'package:azurose/features/player/presentation/widgets/output_chip.dart';
import 'package:azurose/features/player/presentation/widgets/stream_spec_chip.dart';
import 'package:azurose/features/player/presentation/widgets/volume_controls.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/action_menu.dart';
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

/// Whether the layer shows the tonal-gradient fallback backdrop (the
/// radial `primaryContainer` → `surface` wash) instead of the blur.
bool _hasTonalGradient(WidgetTester tester) => tester
    .widgetList<DecoratedBox>(_inLayer(find.byType(DecoratedBox)))
    .any(
      (DecoratedBox box) =>
          box.decoration is BoxDecoration &&
          (box.decoration as BoxDecoration).gradient is RadialGradient,
    );

/// Resolves a cover for [trackKey] the way the existing backdrop test
/// does: fake path plus a library generation bump.
void _resolveCover(FakeBridge bridge, String trackKey) {
  bridge.coverPaths[trackKey] = '/covers/one.png';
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
}

void main() {
  testWidgets('wide: F opens true fullscreen, hiding top bar and player bar', (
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
    expect(find.byType(DesktopTopNav), findsNothing);
    expect(find.byType(NavigationRail), findsNothing);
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

  testWidgets('wide: cover and tabs bottom out flush in one block', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    // WP5.19b: the right column is exactly as tall as the square cover,
    // so the glass card's bottom edge aligns with the cover's bottom.
    final Rect cover = tester.getRect(
      find.descendant(
        of: find.byType(FullPlayerLayer),
        matching: find.byType(FullPlayerCover),
      ),
    );
    final Rect tabs = tester.getRect(
      find.descendant(
        of: find.byType(FullPlayerLayer),
        matching: find.byType(FullPlayerTabs),
      ),
    );
    expect(cover.bottom, closeTo(tabs.bottom, 0.5));
    expect(tester.takeException(), isNull);
  });

  testWidgets('wide: a resolved cover drives the blurred backdrop', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    bridge.coverPaths[testTrack.key] = '/covers/one.png';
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
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    // WP5.19b: the immersive backdrop blurs the cover at sigma 28 under
    // the dark scrim (the file need not exist: the placeholder tile is
    // what actually renders behind the blur in this harness).
    final ImageFiltered backdrop = tester.widget<ImageFiltered>(
      find.descendant(
        of: find.byType(FullPlayerLayer),
        matching: find.byType(ImageFiltered),
      ),
    );
    expect(backdrop.imageFilter, isA<ImageFilter>());
    expect(tester.takeException(), isNull);
  });

  testWidgets('wide: the head heart fills in tertiary when liked', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    bridge.collectionsResult = CollectionsSnapshot(
      generation: 2,
      liked: <String>[testTrack.key],
      playlists: const <PlaylistData>[],
      smart: const <SmartPlaylistData>[],
    );
    bridge.emit(const ProjectionEvent(seq: 2, collectionsChanged: true));
    await tester.pumpAndSettle();
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    final Icon heart = tester.widget<Icon>(
      _inLayer(find.byIcon(AzuroseIcons.favorite)),
    );
    expect(heart.fill, 1);
    expect(
      heart.color,
      Theme.of(tester.element(find.byType(FullPlayerLayer)))
          .colorScheme
          .tertiary,
    );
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
    // WP5.19b: with nothing loaded the one-block layout (and its
    // transport) does not render at all — only the empty state.
    expect(_inLayer(find.byIcon(AzuroseIcons.playArrow)), findsNothing);
  });

  testWidgets('compact: mini tap opens the route on Playing with tabs', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());

    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();

    expect(find.byType(FullPlayerPage), findsOneWidget);
    for (final String label in <String>['Playing', 'Up next', 'Lyrics']) {
      expect(find.text(label), findsOneWidget, reason: label);
    }
    expect(find.byTooltip('Audio'), findsOneWidget);
    // Persistent seek bar + transport sit at the bottom on compact.
    expect(
      find.descendant(
        of: find.byType(FullPlayerPage),
        matching: find.byType(Slider),
      ),
      findsWidgets,
    );
  });

  testWidgets('compact: lyric line click seeks; transport stays visible', (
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

    // Programmatic Audio tab still renders volume controls and output chip.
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

    // Esc closes it too (reopen first).
    containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);
    await _pressKey(tester, LogicalKeyboardKey.escape);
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

  // --- WP5.3 review round 1 fixes (each test fails without its fix) ---

  AppSnapshot queueSnapshot() => testSnapshot(
    current: testTrack,
    playing: true,
    positionS: 15,
    durationS: 240,
    queue: const QueueState(
      revision: 1,
      playNextLen: 2,
      sourceLen: 6,
      playNextPos: 0,
      shuffle: false,
      repeat: RepeatMode.off,
      canNext: true,
      canPrevious: false,
      sourceTitle: 'Album',
      sourceCursor: 0,
      upcomingSourceStart: 1,
      currentRef: QueueRef(section: QueueSection.source, index: 0),
    ),
  );

  void seedQueueTracks(FakeBridge bridge) {
    Track track(String key, String title) => Track(
      key: key,
      title: title,
      artist: 'Artist',
      album: 'Album',
      durationS: 180,
    );
    bridge.playNextQueueTracks = <Track>[
      track('/music/user-one.flac', 'User One'),
      track('/music/user-two.flac', 'User Two'),
    ];
    bridge.sourceQueueTracks = <Track>[
      testTrack,
      track('/music/two.flac', 'Track Two'),
      track('/music/three.flac', 'Track Three'),
    ];
  }

  testWidgets('fix1: failure banner dies when the engine advances', (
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

    // The engine auto-advances to the next (healthy) track.
    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        currentChanged: true,
        current: Track(
          key: '/music/two.flac',
          title: 'Two',
          artist: 'Artist',
          album: 'Album',
          durationS: 200,
        ),
        durationS: 200,
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text("Can't play this file"), findsNothing);
    expect(find.text('Two'), findsWidgets);
  });

  testWidgets('fix1: Skip dismissal persists across reopen (store state)', (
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
    await tester.tap(find.text('Skip'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'next'), hasLength(1));

    // Reopen: the banner must not resurrect (dismissal is not widget-local).
    await _pressKey(tester, LogicalKeyboardKey.escape);
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
    expect(find.text("Can't play this file"), findsNothing);

    // A fresh failure for the (still current) track shows again.
    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        notice: Notice(
          level: NoticeLevel.error,
          code: NoticeCode.playbackFailed,
          text: 'failed again',
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text("Can't play this file"), findsOneWidget);
  });

  testWidgets('fix2: F/Q/L do not fire under a modal dialog', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    final BuildContext context = tester.element(find.byType(LibraryPage));
    // Not awaited: the future completes only when the dialog is popped.
    unawaited(
      showDialog<void>(
        context: context,
        builder: (BuildContext dialogContext) => AlertDialog(
          title: const Text('ModalTitle'),
          actions: <Widget>[
            TextButton(
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: const Text('CloseModal'),
            ),
          ],
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('ModalTitle'), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsNothing);
    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    expect(containerOf(tester).read(supportingPaneProvider).isOpen, isFalse);

    await tester.tap(find.text('CloseModal'));
    await tester.pumpAndSettle();
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
  });

  testWidgets('fix3: Esc ignores a hidden (narrowed) layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    tester.view.physicalSize = const Size(500, 800);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsNothing);

    await _pressKey(tester, LogicalKeyboardKey.escape);
    // Hidden state survives Esc; widening restores the visible layer.
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isTrue);
    tester.view.physicalSize = const Size(1440, 900);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsOneWidget);
  });

  testWidgets('fix4: widening on /player hands off to the layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());
    containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);

    tester.view.physicalSize = const Size(1200, 900);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsNothing);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
    expect(find.byType(PlayerBar), findsNothing);

    // One Esc leaves the player entirely (no second Esc for the route).
    await _pressKey(tester, LogicalKeyboardKey.escape);
    expect(find.byType(FullPlayerLayer), findsNothing);
    expect(find.byType(PlayerBar), findsOneWidget);
  });

  testWidgets('fix5: Ctrl+1 to the current destination closes the layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.digit1);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.digit1);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsNothing);
  });

  testWidgets('fix5: Audio button opens the O4 panel over the layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    // WP5.19b: the header tune button (tooltip "Audio") opens the panel.
    await tester.tap(_inLayer(find.byIcon(AzuroseIcons.tune)));
    await tester.pumpAndSettle();

    // WP5.6: the chip opens the audio panel, not the Settings destination.
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isTrue);
    expect(find.byType(AudioPanel), findsOneWidget);
  });

  testWidgets('fix5: Ctrl+F while on Search closes the layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    containerOf(tester).read(routerProvider).go('/search');
    await tester.pumpAndSettle();
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsOneWidget);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isFalse);
    expect(find.byType(SearchPage), findsOneWidget);
  });

  testWidgets('fix5: route Audio chip opens the O4 panel', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());
    // Stale hidden layer state (e.g. opened wide, then narrowed).
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    containerOf(tester)
        .read(fullPlayerProvider.notifier)
        .selectTab(FullPlayerTab.audio);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Shared output'));
    await tester.pumpAndSettle();

    // WP5.6: the chip opens the O4 panel in place; the stale layer stays closed.
    expect(find.byType(AudioPanel), findsOneWidget);
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isFalse);
  });

  testWidgets(
    'fix6+11: queue Undo snackbar shows on the route; swipe removes',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(400, 800),
        snapshot: queueSnapshot(),
      );
      seedQueueTracks(bridge);
      await tester.tap(find.text('One').first);
      await tester.pumpAndSettle();
      await tester.tap(find.text('Up next'));
      await tester.pumpAndSettle();
      expect(find.text('User One'), findsOneWidget);

      await tester.drag(find.text('User One'), const Offset(-400, 0));
      await tester.pumpAndSettle();

      expect(_calls(bridge, 'removeFromQueue'), hasLength(1));
      // The engine arms the undo slot; only then does the snackbar show
      // (through the route's own ActionSnackBarHost, fix 6).
      final int nextSeq =
          containerOf(tester).read(projectionProvider).snapshot!.seq + 1;
      bridge.emit(
        ProjectionEvent(
          seq: nextSeq,
          undo: const UndoAvailable(
            kind: UndoKind.removeFromQueue,
            token: 42,
            expiresAtMs: 1000,
          ),
        ),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 300));
      expect(
        containerOf(tester).read(actionSnackBarProvider).current.value?.text,
        contains('User One'),
      );
      expect(find.textContaining('Removed'), findsOneWidget);
      expect(find.text('Undo'), findsOneWidget);
    },
  );

  testWidgets('fix7: covered page leaves the focus order', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    final Finder pageFinder = find.byType(LibraryPage);
    expect(pageFinder, findsOneWidget);
    final Element pageElement = tester.element(pageFinder);
    bool sawExclude = false;
    pageElement.visitAncestorElements((Element element) {
      if (element.widget is ExcludeFocus &&
          (element.widget as ExcludeFocus).excluding) {
        sawExclude = true;
        return false;
      }
      return true;
    });
    expect(sawExclude, isTrue);

    for (int i = 0; i < 8; i++) {
      await tester.sendKeyDownEvent(LogicalKeyboardKey.tab);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.tab);
      await tester.pump();
    }
    bool focusInPage = false;
    FocusManager.instance.primaryFocus?.context?.visitAncestorElements((
      Element element,
    ) {
      if (element.widget.runtimeType.toString() == 'LibraryPage') {
        focusInPage = true;
        return false;
      }
      return true;
    });
    expect(focusInPage, isFalse);
  });

  testWidgets('fix8: no overflow at 1100x650 with the failure banner', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1100, 650),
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
    expect(tester.takeException(), isNull);
    expect(find.text("Can't play this file"), findsOneWidget);
  });

  testWidgets('fix8: no overflow at 1280x720 with the failure banner', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1280, 720),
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
    expect(tester.takeException(), isNull);
  });

  testWidgets('fix8: no overflow at stacked 900x500', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(900, 500),
      snapshot: queueSnapshot(),
    );
    seedQueueTracks(bridge);
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
  });

  // ---- WP5.19b round 1 (Hydrogen) ----

  testWidgets('r1: disableAnimations (power tier) with a cover keeps the tonal '
      'backdrop and never blurs', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(
        platform: const PlatformState(
          power: PowerTier(
            profile: PowerProfile.powerSaver,
            tier: RenderTier(
              enableAnimations: false,
              pollIntervalMs: 1000,
              scanThreads: 2,
            ),
          ),
        ),
      ),
    );
    _resolveCover(bridge, testTrack.key);
    await tester.pumpAndSettle();
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    // The app folds the tier into MediaQuery.disableAnimations.
    expect(
      MediaQuery.disableAnimationsOf(
        tester.element(find.byType(FullPlayerLayer)),
      ),
      isTrue,
    );

    expect(_inLayer(find.byType(ImageFiltered)), findsNothing);
    expect(_hasTonalGradient(tester), isTrue);
    expect(tester.takeException(), isNull);
  });

  testWidgets('r1: Settings enableAnimations off with a cover keeps the tonal '
      'backdrop and never blurs', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    bridge.appSettings = AppSettings.defaults().copyWith(
      enableAnimations: false,
    );
    bridge.emit(const ProjectionEvent(seq: 2, settingsChanged: true));
    await tester.pumpAndSettle();
    expect(
      MediaQuery.disableAnimationsOf(tester.element(find.byType(AppShell))),
      isTrue,
    );
    _resolveCover(bridge, testTrack.key);
    await tester.pumpAndSettle();
    await _pressKey(tester, LogicalKeyboardKey.keyF);

    expect(_inLayer(find.byType(ImageFiltered)), findsNothing);
    expect(_hasTonalGradient(tester), isTrue);
    expect(tester.takeException(), isNull);
  });

  testWidgets('r1: stacked 900 dp in Light over a cover is readable and keeps '
      'the heart, transport styling and chip fills', (
    WidgetTester tester,
  ) async {
    const Track stackedTrack = Track(
      key: '/music/stacked.flac',
      title: 'Stacked',
      artist: 'Artist',
      album: 'Album',
      durationS: 240,
      codec: 'FLAC',
      sampleRate: 96000,
      bitsPerSample: 24,
      bitrateKbps: 1000,
    );
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(900, 700),
      snapshot: testSnapshot(
        current: stackedTrack,
        playing: true,
        positionS: 15,
        durationS: 240,
        queue: const QueueState(
          revision: 1,
          playNextLen: 0,
          sourceLen: 3,
          playNextPos: 0,
          shuffle: true,
          repeat: RepeatMode.off,
          canNext: true,
          canPrevious: true,
        ),
      ),
    );
    _resolveCover(bridge, stackedTrack.key);
    await tester.pumpAndSettle();
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(tester.takeException(), isNull);

    // The blurred backdrop really is up (the positive control).
    expect(_inLayer(find.byType(ImageFiltered)), findsOneWidget);

    // Title in the on-media foreground; artist album line too. (The
    // Up next tab's now-playing row repeats the title text, hence
    // `.first` — the head block comes first in the layer.)
    final Text title = tester.widget<Text>(
      _inLayer(find.text(stackedTrack.title)).first,
    );
    expect(title.style?.color, Colors.white);

    // The favourite button is present in the stacked title block,
    // unliked in the on-media foreground.
    final Icon heart = tester.widget<Icon>(
      _inLayer(find.byIcon(AzuroseIcons.favorite)),
    );
    expect(heart.color, Colors.white);
    expect(heart.fill, 0);

    // Header overflow trigger takes the same foreground.
    final ActionMenuButton overflow = tester.widget<ActionMenuButton>(
      _inLayer(find.byType(ActionMenuButton)).first,
    );
    expect(overflow.iconColor, Colors.white);

    // Transport: foreground via the button style (never a baked icon
    // colour), so selected and disabled still resolve. Shuffle is
    // selected here; previous is enabled.
    final IconButton shuffle = tester.widget<IconButton>(
      _inLayer(find.widgetWithIcon(IconButton, AzuroseIcons.shuffle)),
    );
    expect(shuffle.isSelected, isTrue);
    expect(
      tester.widget<Icon>(_inLayer(find.byIcon(AzuroseIcons.shuffle))).color,
      isNull,
    );
    expect(
      shuffle.style?.foregroundColor?.resolve(<WidgetState>{}),
      Colors.white,
    );
    expect(
      shuffle.style?.foregroundColor?.resolve(<WidgetState>{
        WidgetState.selected,
      }),
      Colors.white,
    );
    expect(
      shuffle.style?.foregroundColor?.resolve(<WidgetState>{
        WidgetState.disabled,
      }),
      Colors.white.withValues(alpha: 0.38),
    );

    // The stacked (non-embedded) transport carries volume, in the
    // same on-media foreground.
    expect(_inLayer(find.byType(VolumeControls)), findsOneWidget);
    final VolumeControls volume = tester.widget<VolumeControls>(
      _inLayer(find.byType(VolumeControls)),
    );
    expect(volume.foregroundColor, Colors.white);

    // Chips over the scrim carry the explicit surface fill, not a
    // bare outline with dark label text.
    final ColorScheme scheme = Theme.of(
      tester.element(find.byType(FullPlayerLayer)),
    ).colorScheme;
    expect(
      tester
          .widget<StreamSpecChip>(_inLayer(find.byType(StreamSpecChip)))
          .onDarkBackdrop,
      isTrue,
    );
    expect(
      tester
          .widget<OutputChip>(_inLayer(find.byType(OutputChip)))
          .onDarkBackdrop,
      isTrue,
    );
    final Chip specChip = tester.widget<Chip>(_inLayer(find.byType(Chip)));
    expect(specChip.backgroundColor, scheme.surfaceContainerHigh);
    expect(specChip.labelStyle?.color, scheme.onSurface);
    final ActionChip outputChip = tester.widget<ActionChip>(
      _inLayer(find.byType(ActionChip)),
    );
    expect(outputChip.backgroundColor, scheme.surfaceContainerHigh);
    expect(outputChip.labelStyle?.color, scheme.onSurface);
  });

  for (final Size size in <Size>[
    const Size(1000, 560),
    const Size(1100, 650),
  ]) {
    testWidgets(
      'r1: no overflow at ${size.width.toInt()}x${size.height.toInt()} '
      'with a two-line title, spec chip and failure banner',
      (WidgetTester tester) async {
        const String longTitle =
            'A very long track title that keeps wrapping onto a second '
            'line in the head block';
        const Track longTrack = Track(
          key: '/music/long.flac',
          title: longTitle,
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
          codec: 'FLAC',
          sampleRate: 96000,
          bitsPerSample: 24,
          bitrateKbps: 1000,
        );
        final FakeBridge bridge = await pumpApp(
          tester,
          size: size,
          snapshot: testSnapshot(
            current: longTrack,
            playing: true,
            positionS: 15,
            durationS: 240,
            queue: _queue,
          ),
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

        expect(tester.takeException(), isNull);
        final Text title = tester.widget<Text>(
          _inLayer(find.text(longTitle)).first,
        );
        expect(title.maxLines, 2);
        expect(find.text('FLAC · 96 kHz · 24-bit · 1000 kbps'), findsOneWidget);
        expect(find.text("Can't play this file"), findsOneWidget);
        expect(_inLayer(find.byType(FullPlayerTabs)), findsOneWidget);
      },
    );
  }

  testWidgets('fix9: route close pops back to the page underneath', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());
    containerOf(tester).read(routerProvider).go('/playlists');
    await tester.pumpAndSettle();
    expect(find.byType(PlaylistsPage), findsOneWidget);

    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);

    // Compact header chevron-down close button (Compose NowPlayingScreen parity).
    await tester.tap(
      find.descendant(
        of: find.byType(AppBar),
        matching: find.byIcon(AzuroseIcons.keyboardArrowDown),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsNothing);
    expect(find.byType(PlaylistsPage), findsOneWidget);
  });

  testWidgets('fix9: Q twice on medium pushes only one route copy', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(800, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    expect(find.byType(FullPlayerPage), findsOneWidget);
    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    expect(find.byType(FullPlayerPage), findsOneWidget);
    await _pressKey(tester, LogicalKeyboardKey.escape);
    expect(find.byType(FullPlayerPage), findsNothing);
  });

  testWidgets('nit: transport controls stay pinned on Playing and Lyrics', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    // Volume moved into the AudioPanel sheet, leaving only the seek slider on Playing.
    expect(find.byType(Slider), findsOneWidget);
    await tester.tap(find.text('Lyrics'));
    await tester.pumpAndSettle();
    expect(find.byType(Slider), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.pause), findsOneWidget);
  });

  testWidgets('nit: cover swipes skip and swipe-down closes', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(400, 800),
      snapshot: _playing(),
    );
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    final Finder cover = find.byType(FullPlayerCover);
    expect(cover, findsOneWidget);

    await tester.fling(cover, const Offset(-400, 0), 900);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'next'), hasLength(1));
    await tester.fling(cover, const Offset(400, 0), 900);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'previous'), hasLength(1));

    await tester.fling(cover, const Offset(0, 400), 900);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsNothing);
  });

  testWidgets('nit: close tooltip carries its Esc shortcut', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byTooltip('Close full player (Esc)'), findsOneWidget);
  });

  // --- WP5.3 review round 2 fixes ---

  const Notice failedNotice = Notice(
    level: NoticeLevel.error,
    code: NoticeCode.playbackFailed,
    text: 'failed',
  );

  testWidgets('fix1: press-play retry (playing:true) clears the banner', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    bridge.emit(const ProjectionEvent(seq: 2, notice: failedNotice));
    await tester.pumpAndSettle();
    expect(find.text("Can't play this file"), findsOneWidget);

    // Output-device failure: "press play to retry" - the retry starts
    // (playing:true for the same track) and works; no notice follows.
    bridge.emit(const ProjectionEvent(seq: 3, playing: true));
    await tester.pumpAndSettle();
    expect(find.text("Can't play this file"), findsNothing);
  });

  testWidgets('fix1: A fails, B plays, back to A - no stale banner', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: _playing(),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    bridge.emit(const ProjectionEvent(seq: 2, notice: failedNotice));
    await tester.pumpAndSettle();
    const Track trackB = Track(
      key: '/music/two.flac',
      title: 'Two',
      artist: 'Artist',
      album: 'Album',
      durationS: 200,
    );
    bridge.emit(
      const ProjectionEvent(seq: 3, currentChanged: true, current: trackB),
    );
    await tester.pumpAndSettle();
    bridge.emit(
      const ProjectionEvent(seq: 4, currentChanged: true, current: testTrack),
    );
    await tester.pumpAndSettle();
    expect(find.text("Can't play this file"), findsNothing);
  });

  testWidgets('fix2: Dismissible key carries the track key', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(400, 800),
      snapshot: queueSnapshot(),
    );
    seedQueueTracks(bridge);
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Up next'));
    await tester.pumpAndSettle();

    final Dismissible dismissible =
        tester.widgetList(find.byType(Dismissible)).first as Dismissible;
    expect(
      dismissible.key,
      const ValueKey<(QueueRef, String)>((
        QueueRef(section: QueueSection.playNext, index: 0),
        '/music/user-one.flac',
      )),
    );
  });

  testWidgets('fix3: closing the player under an Undo bar loses nothing', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(400, 800),
      snapshot: queueSnapshot(),
    );
    seedQueueTracks(bridge);
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Up next'));
    await tester.pumpAndSettle();
    await tester.drag(find.text('User One'), const Offset(-400, 0));
    await tester.pumpAndSettle();
    final int nextSeq =
        containerOf(tester).read(projectionProvider).snapshot!.seq + 1;
    bridge.emit(
      ProjectionEvent(
        seq: nextSeq,
        undo: const UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 42,
          expiresAtMs: 1000,
        ),
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Undo'), findsOneWidget);

    // Close the player while Undo shows: with two hosts this threw in
    // the shell host's setState and lost the Undo (fix 3).
    await _pressKey(tester, LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsNothing);
    expect(tester.takeException(), isNull);
    // The single app-root host still shows it over the shell.
    expect(find.text('Undo'), findsOneWidget);
  });

  testWidgets('fix4: layer Audio chip on /settings/audio closes layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    containerOf(tester).read(routerProvider).go(SettingsRoutes.group('audio'));
    await tester.pumpAndSettle();
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerLayer), findsOneWidget);

    await tester.tap(_inLayer(find.text('Shared output')));
    await tester.pumpAndSettle();
    // WP5.6: O4 replaces the Settings hop; the layer stays under the panel.
    expect(find.byType(AudioPanel), findsOneWidget);
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isTrue);
  });

  testWidgets('fix4: Ctrl+F search on /search uncovers results', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    containerOf(tester).read(routerProvider).go('/search');
    await tester.pumpAndSettle();
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.pumpAndSettle();
    expect(find.byType(DesktopTopNav), findsNothing);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isFalse);
    expect(find.byType(FullPlayerLayer), findsNothing);
  });

  testWidgets('fix4 gap: Ctrl+2 destination shortcut closes the layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
    expect(find.byType(DesktopTopNav), findsNothing);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.digit2);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isFalse);
    expect(find.byType(PlaylistsPage), findsOneWidget);
  });

  testWidgets('nit: hidden pane does not take Esc/Alt+Left on the route', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    expect(containerOf(tester).read(supportingPaneProvider).isOpen, isTrue);
    tester.view.physicalSize = const Size(500, 800);
    await tester.pumpAndSettle();
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.escape);
    expect(find.byType(FullPlayerPage), findsNothing);
    // The hidden pane was not the Esc target: it survives underneath.
    expect(containerOf(tester).read(supportingPaneProvider).isOpen, isTrue);
  });

  testWidgets('nit: F does not close the layer under an open queue menu', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    // WP5.6 adds a header overflow; target the queue pane's own menu.
    await tester.tap(
      find.descendant(
        of: find.byType(UpNextTab),
        matching: find.byTooltip('Queue options'),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Go to current track'), findsOneWidget);

    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
  });

  testWidgets('nit: route title bar honours ShowTitlebar off', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(800, 900),
      snapshot: _playing(),
    );
    bridge.shellSettingsValue = const ShellSettings(
      showTitlebar: false,
      sidebarVisible: true,
    );
    final int seq = containerOf(tester).read(projectionProvider).snapshot!.seq;
    bridge.emit(ProjectionEvent(seq: seq + 1, settingsChanged: true));
    await tester.pumpAndSettle();

    containerOf(tester).read(routerProvider).push(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);
    expect(
      find.descendant(
        of: find.byType(FullPlayerPage),
        matching: find.byIcon(AzuroseIcons.minimize),
      ),
      findsNothing,
    );
  });

  testWidgets('nit: widening over Settings playback raises no assert', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(400, 800), snapshot: _playing());
    containerOf(tester).read(routerProvider).go('/settings/playback');
    await tester.pumpAndSettle();
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);

    tester.view.physicalSize = const Size(1200, 900);
    await tester.pumpAndSettle();
    expect(tester.takeException(), isNull);
    expect(find.byType(FullPlayerLayer), findsOneWidget);
  });

  testWidgets('gap: stacked cover shrinks at short heights', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(900, 500), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    final FullPlayerCover cover = tester.widget(
      _inLayer(find.byType(FullPlayerCover)),
    );
    expect(cover.extent, isNotNull);
    expect(cover.extent, lessThan(160));
  });

  testWidgets('gap: F on the route leaves it, never toggles hidden layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(800, 900), snapshot: _playing());
    await _pressKey(tester, LogicalKeyboardKey.keyQ);
    expect(find.byType(FullPlayerPage), findsOneWidget);
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.byType(FullPlayerPage), findsNothing);
    expect(containerOf(tester).read(fullPlayerProvider).layerOpen, isFalse);
  });

  testWidgets('D-28: local FLAC spec chip in the layer', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: testSnapshot(
        current: const Track(
          key: '/music/one.flac',
          title: 'One',
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
          codec: 'FLAC',
          sampleRate: 44100,
          bitsPerSample: 16,
          bitrateKbps: 124,
        ),
        playing: true,
        positionS: 15,
        durationS: 240,
        queue: _queue,
      ),
    );
    await _pressKey(tester, LogicalKeyboardKey.keyF);
    expect(find.text('FLAC · 44.1 kHz · 16-bit · 124 kbps'), findsOneWidget);
  });

  testWidgets('D-28: lossy MP3 spec chip has no bit depth', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(400, 800),
      snapshot: testSnapshot(
        current: const Track(
          key: '/music/one.mp3',
          title: 'One',
          artist: 'Artist',
          album: 'Album',
          durationS: 240,
          codec: 'MP3',
          sampleRate: 44100,
          bitrateKbps: 320,
        ),
        playing: true,
        positionS: 15,
        durationS: 240,
        queue: _queue,
      ),
    );
    await tester.tap(find.text('One').first);
    await tester.pumpAndSettle();
    // On compact, track audio specs live in the AudioPanel sheet opened from the header.
    await tester.tap(find.byTooltip('Audio'));
    await tester.pumpAndSettle();
    expect(find.text('MP3 · 44.1 kHz · 320 kbps'), findsOneWidget);
  });

  testWidgets('D-28/O4: player-bar tune button opens the audio panel', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
    // WP5.19b: the chip left the bar; the tune button opens the panel.
    await tester.tap(
      find.descendant(
        of: find.byType(PlayerBar),
        matching: find.byIcon(AzuroseIcons.tune),
      ),
    );
    await tester.pumpAndSettle();
    // WP5.6: the chip opens the O4 panel in place, not the Settings destination.
    expect(find.byType(AudioPanel), findsOneWidget);
    expect(
      containerOf(tester)
          .read(routerProvider)
          .routerDelegate
          .currentConfiguration
          .uri
          .path,
      '/library',
    );
  });
}
