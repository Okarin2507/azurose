/// Lyrics tab tests (WP5.4, UX_SPEC §4.6 S10): synced highlight following
/// the position notifier without rebuilding the pane per tick, click-to-seek,
/// plain lyrics, and the empty/search-online states.
@TestOn('vm')
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/player/presentation/widgets/lyrics_tab.dart';
import 'package:azurose/features/player/presentation/widgets/synced_lyrics_view.dart';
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
    expect(find.text('Source: LRC · Synced'), findsOneWidget);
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
    await tester.pumpAndSettle();
    expect(_lineColor(tester, 'Third line'), scheme.primary);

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

  testWidgets('no lyrics shows Search online, which applies the best hit', (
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
    expect(
      bridge.calls.where(
        (BridgeCall call) => call.name == 'searchOnlineLyrics',
      ),
      hasLength(1),
    );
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

  testWidgets('search with no hits snackbar says so', (
    WidgetTester tester,
  ) async {
    final (_, ProviderContainer container) = await _pumpLyrics(tester);
    await tester.tap(find.text('Search online'));
    await tester.pumpAndSettle();
    expect(
      container.read(actionSnackBarProvider).current.value?.text,
      'No lyrics found online',
    );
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

  testWidgets('nothing playing shows the nothing-playing state', (
    WidgetTester tester,
  ) async {
    await _pumpLyrics(tester, snapshot: testSnapshot(seq: 1));
    expect(find.text('Nothing playing'), findsOneWidget);
  });
}
