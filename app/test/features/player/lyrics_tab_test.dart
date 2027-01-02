/// Lyrics tab tests (WP5.4, UX_SPEC §4.6 S10): synced highlight following
/// the position notifier without rebuilding the pane per tick, click-to-seek,
/// plain lyrics, and the empty/search-online states.
@TestOn('vm')
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/lyrics_tab.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/lyric_picker_dialog.dart';
import 'package:azurose/features/player/presentation/widgets/full_player/synced_lyrics_view.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';

import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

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

const LyricsDoc _plainDoc = LyricsDoc(
  lines: <LyricLine>[
    LyricLine(seconds: -1, text: 'Plain one'),
    LyricLine(seconds: -1, text: 'Plain two'),
  ],
  isSynced: false,
  source: 'TAG',
);

Future<(FakeBridge, ProviderContainer)> _pumpLyrics(
  WidgetTester tester, {
  LyricsDoc? doc,
  bool autoEmit = true,
  bool reloadFails = false,
  AppSnapshot? snapshot,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(400, 800);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot:
        snapshot ??
        testSnapshot(
          seq: 1,
          current: testTrack,
          playing: true,
          positionS: 15,
          durationS: 240,
        ),
  );
  bridge.currentLyricsDoc = doc;
  bridge.autoEmitLyricsOnReload = autoEmit;
  bridge.reloadLyricsFails = reloadFails;
  addTearDown(bridge.dispose);
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        theme: ThemeData(
          colorScheme: ColorScheme.fromSeed(seedColor: const Color(0xFF6750A4)),
          useMaterial3: true,
        ),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: const Scaffold(body: SizedBox(width: 360, child: LyricsTab())),
      ),
    ),
  );
  if (autoEmit) {
    await tester.pumpAndSettle();
  } else {
    // The loading state's indeterminate bar never settles; pump two frames.
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
  }
  return (bridge, container);
}

Color? _lineColor(WidgetTester tester, String text) =>
    tester.widget<Text>(find.text(text)).style?.color;

void main() {
  testWidgets('synced lyrics highlight the active line and seek on tap', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpLyrics(
      tester,
      doc: _syncedDoc,
    );
    // Position 15s: the 10s line is active.
    expect(find.text('Second line'), findsOneWidget);
    final ColorScheme scheme = Theme.of(
      tester.element(find.text('Second line')),
    ).colorScheme;
    expect(_lineColor(tester, 'Second line'), scheme.primary);
    expect(_lineColor(tester, 'First line'), isNot(scheme.primary));
    // The active line's pill carries the filled Material music_note_2 glyph
    // vertically centred against the text, exactly once in the view.
    final Icon note = tester.widget<Icon>(
      find.descendant(
        of: find.byType(SyncedLyricsView),
        matching: find.byIcon(AzuroseIcons.musicNote2),
      ),
    );
    expect(note.fill, 1);
    expect(note.size, 20);
    expect(note.color, scheme.primary);
    final Row activeRow = tester.widget<Row>(
      find.ancestor(
        of: find.byIcon(AzuroseIcons.musicNote2),
        matching: find.byType(Row),
      ),
    );
    expect(activeRow.crossAxisAlignment, CrossAxisAlignment.center);
    expect(find.text('Source: LRC · Synced'), findsOneWidget);
    // Header lookup and reload use icon buttons with accessible tooltips.
    expect(find.byTooltip('Search online'), findsOneWidget);
    expect(find.byTooltip('Reload'), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.search), findsOneWidget);
    expect(find.byIcon(AzuroseIcons.refresh), findsOneWidget);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'reloadLyrics'),
      hasLength(1),
    );

    final Widget secondBefore = tester.widget(find.text('Second line'));
    container.read(playbackPositionProvider).value = 17;
    await tester.pump();
    // Same line: the pane did not rebuild (same widget instance survives).
    expect(
      identical(tester.widget(find.text('Second line')), secondBefore),
      isTrue,
    );

    container.read(playbackPositionProvider).value = 25;
    // Mid-transition frame: animation progresses smoothly before settling.
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 120));
    await tester.pumpAndSettle();
    expect(_lineColor(tester, 'Third line'), scheme.primary);
    expect(
      find.descendant(
        of: find.byType(SyncedLyricsView),
        matching: find.byIcon(AzuroseIcons.musicNote2),
      ),
      findsOneWidget,
    );

    await tester.tap(find.text('Fourth line'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls
          .where((BridgeCall call) => call.name == 'seek')
          .single
          .argument,
      30.0,
    );
  });

  testWidgets('plain lyrics show labelled and never seek', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpLyrics(tester, doc: _plainDoc);
    expect(find.text('Plain one'), findsOneWidget);
    expect(find.text('Source: TAG · Not synced'), findsOneWidget);
    await tester.tap(find.text('Plain one'));
    await tester.pumpAndSettle();
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'seek'),
      isEmpty,
    );
  });

  testWidgets('no lyrics shows Search online, which opens the picker', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpLyrics(tester);
    expect(find.text('No lyrics for this track'), findsOneWidget);
    bridge.onlineLyricsCandidates = const <OnlineLyricCandidate>[
      OnlineLyricCandidate(
        id: '1',
        title: 'One',
        artist: 'Artist',
        album: 'Album',
        source: 'LRCLIB',
        text: '[00:01.00]Online line',
        synced: true,
        best: true,
      ),
    ];
    await tester.tap(find.text('Search online'));
    await tester.pumpAndSettle();

    // WP5.6: the picker lists candidates instead of applying the best one blind.
    expect(find.byType(LyricPickerDialog), findsOneWidget);
    expect(
      bridge.calls.where(
        (BridgeCall call) => call.name == 'searchOnlineLyrics',
      ),
      hasLength(1),
    );
    await tester.tap(find.text('Use these lyrics'));
    await tester.pumpAndSettle();
    final BridgeCall applied = bridge.calls.singleWhere(
      (BridgeCall call) => call.name == 'applyLyrics',
    );
    expect(applied.argument, testTrack.key);

    // The engine answers the apply with the saved doc (seq 3: the reload
    // auto-emit took seq 2).
    bridge.emit(
      ProjectionEvent(
        seq: 3,
        lyricsChanged: true,
        lyrics: LyricsUpdated(
          trackId: testTrack.key,
          doc: const LyricsDoc(
            lines: <LyricLine>[LyricLine(seconds: 1, text: 'Online line')],
            isSynced: true,
            source: 'LRC',
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Online line'), findsOneWidget);
    expect(find.byType(SyncedLyricsView), findsOneWidget);
  });

  testWidgets('search with no hits keeps the picker open and says so', (
    WidgetTester tester,
  ) async {
    await _pumpLyrics(tester);
    await tester.tap(find.text('Search online'));
    await tester.pumpAndSettle();
    expect(find.byType(LyricPickerDialog), findsOneWidget);
    expect(find.text('No lyrics found for this track.'), findsOneWidget);
    final FilledButton apply = tester.widget<FilledButton>(
      find.widgetWithText(FilledButton, 'Use these lyrics'),
    );
    expect(apply.onPressed, isNull);
  });

  testWidgets('loading state shows while the engine has not answered', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpLyrics(tester, autoEmit: false);
    // pumpAndSettle cannot be used here: the indeterminate progress bar
    // animates forever. One frame is enough to see the loading state.
    expect(find.text('Loading lyrics'), findsOneWidget);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'reloadLyrics'),
      hasLength(1),
    );
  });

  testWidgets('opened mid-song lands on the active line, not line 0', (
    WidgetTester tester,
  ) async {
    final LyricsDoc longDoc = LyricsDoc(
      lines: <LyricLine>[
        for (int i = 0; i < 40; i++)
          LyricLine(seconds: i * 10.0, text: 'Line $i'),
      ],
      isSynced: true,
      source: 'LRC',
    );
    final (_, ProviderContainer container) = await _pumpLyrics(
      tester,
      doc: longDoc,
      snapshot: testSnapshot(
        seq: 1,
        current: testTrack,
        playing: false,
        positionS: 305,
        durationS: 400,
      ),
    );
    expect(container.read(playbackPositionProvider).value, 305);
    // Line 30 (300 s) is built and highlighted: the view scrolled there
    // on open instead of sitting at the top.
    expect(find.text('Line 30'), findsOneWidget);
    final ColorScheme scheme = Theme.of(tester.element(find.text('Line 30')))
        .colorScheme;
    expect(_lineColor(tester, 'Line 30'), scheme.primary);
    final ScrollPosition position = tester
        .state<ScrollableState>(find.byType(Scrollable).first)
        .position;
    expect(position.pixels, greaterThan(100));
  });

  Future<void> expectActiveLineVisibleMidSong(
    WidgetTester tester,
    String Function(int index) lineText,
  ) async {
    final LyricsDoc doc = LyricsDoc(
      lines: <LyricLine>[
        for (int i = 0; i < 60; i++)
          LyricLine(seconds: i * 10.0, text: lineText(i)),
      ],
      isSynced: true,
      source: 'LRC',
    );
    await _pumpLyrics(
      tester,
      doc: doc,
      snapshot: testSnapshot(
        seq: 1,
        current: testTrack,
        playing: false,
        positionS: 505,
        durationS: 600,
      ),
    );
    // Line 50 (500 s) is built, highlighted and inside the viewport.
    final Finder active = find.text(lineText(50));
    expect(active, findsOneWidget);
    final ColorScheme scheme = Theme.of(tester.element(active)).colorScheme;
    expect(_lineColor(tester, lineText(50)), scheme.primary);
    final Rect viewport = tester.getRect(find.byType(Scrollable).first);
    final Rect line = tester.getRect(active);
    expect(line.top, greaterThanOrEqualTo(viewport.top));
    expect(line.bottom, lessThanOrEqualTo(viewport.bottom));
  }

  testWidgets('mid-song open finds the active line past a short first line', (
    WidgetTester tester,
  ) async {
    // A one-word first line, then lines that wrap to several rows: an
    // estimate from line 0's height alone lands far short (round 3 nit).
    await expectActiveLineVisibleMidSong(
      tester,
      (int i) => i == 0
          ? 'Intro'
          : 'Line $i ${List<String>.filled(24, 'la').join(' ')} wraps',
    );
  });

  testWidgets('mid-song open finds the active line past a tall first line', (
    WidgetTester tester,
  ) async {
    // The inverse: a wrapping first line, then short lines (overshoot).
    await expectActiveLineVisibleMidSong(
      tester,
      (int i) => i == 0
          ? 'Intro ${List<String>.filled(40, 'la').join(' ')} wraps'
          : 'Line $i',
    );
  });

  testWidgets('nothing playing shows the nothing-playing state', (
    WidgetTester tester,
  ) async {
    await _pumpLyrics(tester, snapshot: testSnapshot(seq: 1));
    expect(find.text('Nothing playing'), findsOneWidget);
  });

  testWidgets('a failed reload leaves the loading state for the error state', (
    WidgetTester tester,
  ) async {
    await _pumpLyrics(tester, reloadFails: true);
    expect(find.text("Can't read the lyrics file"), findsOneWidget);
    expect(find.text('Reload'), findsOneWidget);
  });

  testWidgets('a search finishing after a track change applies nothing', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpLyrics(
      tester,
    );
    expect(find.text('No lyrics for this track'), findsOneWidget);

    // Slow provider search; the user skips mid-search.
    final Completer<List<OnlineLyricCandidate>> gate =
        Completer<List<OnlineLyricCandidate>>();
    bridge.lyricsSearchGate = gate;
    bridge.autoEmitLyricsOnReload = false;
    await tester.tap(find.text('Search online'));
    await tester.pump();
    const Track nextTrack = Track(
      key: '/music/two.flac',
      title: 'Two',
      artist: 'Artist',
      album: 'Album',
      durationS: 240,
    );
    bridge.emit(
      const ProjectionEvent(seq: 3, currentChanged: true, current: nextTrack),
    );
    await tester.pump();

    gate.complete(const <OnlineLyricCandidate>[
      OnlineLyricCandidate(
        id: '1',
        title: 'One',
        artist: 'Artist',
        album: 'Album',
        source: 'LRCLIB',
        text: '[00:01.00]Stale line',
        synced: true,
        best: true,
      ),
    ]);
    // The new track is still loading (no auto-emit), so pump frames only:
    // pumpAndSettle would spin on the indeterminate progress bar.
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    // A finished search never applies by itself, and never to the old track.
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'applyLyrics'),
      isEmpty,
    );
    expect(container.read(actionSnackBarProvider).current.value, isNull);

    // Close the picker; the new track's empty state re-enables Search online.
    await tester.tap(
      find.descendant(
        of: find.byType(LyricPickerDialog),
        matching: find.byTooltip('Close'),
      ),
    );
    // The new track is still loading without an auto-emit: frames only.
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    bridge.emit(
      const ProjectionEvent(
        seq: 4,
        lyricsChanged: true,
        lyrics: LyricsUpdated(trackId: '/music/two.flac', doc: null),
      ),
    );
    await tester.pumpAndSettle();
    final FilledButton button = tester.widget<FilledButton>(
      find.widgetWithText(FilledButton, 'Search online'),
    );
    expect(button.onPressed, isNotNull);
  });
}
