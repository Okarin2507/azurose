/// Up next pane tests (WP5.4, UX_SPEC §4.6 S9): the two-section queue,
/// drag reorder (within and across sections), selection + remove, the Undo
/// snackbar flow, clear scopes, save-as-playlist, and the catalogue menus.
@TestOn('vm')
library;

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/features/player/application/queue_controller.dart';
import 'package:azurose/features/player/presentation/widgets/queue/up_next_tab.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/gestures.dart' show kSecondaryButton;
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../../support/fake_bridge.dart';

Track _track(String key, String title) => Track(
  key: key,
  title: title,
  artist: 'Artist',
  album: 'Album',
  durationS: 180,
);

const Track _current = Track(
  key: '/music/source-two.flac',
  title: 'Source Two',
  artist: 'Artist',
  album: 'Afterglow',
  durationS: 180,
);

final List<Track> _sourceTracks = <Track>[
  _track('/music/source-one.flac', 'Source One'),
  _current,
  _track('/music/source-three.flac', 'Source Three'),
  _track('/music/source-four.flac', 'Source Four'),
];

final List<Track> _playNextTracks = <Track>[
  _track('/music/user-one.flac', 'User One'),
  _track('/music/user-two.flac', 'User Two'),
];

/// A playing snapshot: source track 2 of 4 playing, two user tracks queued.
AppSnapshot _snapshot() => testSnapshot(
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

Future<(FakeBridge, ProviderContainer)> _pumpUpNext(
  WidgetTester tester, {
  AppSnapshot? snapshot,
  List<Track>? playNext,
  List<Track>? source,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1200, 900);
  addTearDown(tester.view.reset);
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: snapshot ?? _snapshot(),
  );
  bridge.playNextQueueTracks = List<Track>.of(playNext ?? _playNextTracks);
  bridge.sourceQueueTracks = List<Track>.of(source ?? _sourceTracks);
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
        home: const Scaffold(body: SizedBox(width: 360, child: UpNextTab())),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return (bridge, container);
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

Finder _rowFor(QueueRef ref) => find.descendant(
  of: find.byKey(ValueKey<QueueRef>(ref)),
  matching: find.byType(ListTile),
);

/// Focuses the given queue row's ListTile (its keyboard owner).
void _focusRow(WidgetTester tester, QueueRef ref) {
  final Finder tile = find.descendant(
    of: find.byKey(ValueKey<QueueRef>(ref)),
    matching: find.byType(ListTile),
  );
  tester.widget<ListTile>(tile).focusNode!.requestFocus();
}

/// Drags [from] down by [dy] in stepped moves, the way a pointer would.
Future<void> _dragDownBy(WidgetTester tester, Finder handle, double dy) async {
  final TestGesture gesture = await tester.startGesture(
    tester.getCenter(handle),
  );
  await tester.pump(const Duration(milliseconds: 600));
  final int steps = (dy / 30).ceil();
  for (int step = 0; step < steps; step++) {
    await gesture.moveBy(Offset(0, dy / steps));
    await tester.pump();
  }
  await gesture.up();
  await tester.pumpAndSettle();
}

void main() {
  testWidgets(
    'shows Now playing, Play next and Next from, played rows hidden',
    (WidgetTester tester) async {
      await _pumpUpNext(tester);

      expect(find.text('Now playing'), findsOneWidget);
      expect(find.text('Source Two'), findsOneWidget);
      expect(find.text('Play next · 2'), findsOneWidget);
      expect(find.text('Next from Afterglow · 2 of 4'), findsOneWidget);
      expect(find.text('User One'), findsOneWidget);
      expect(find.text('User Two'), findsOneWidget);
      expect(find.text('Source Three'), findsOneWidget);
      expect(find.text('Source Four'), findsOneWidget);
      // The played source row (before the cursor) is not listed.
      expect(find.text('Source One'), findsNothing);
      expect(find.textContaining('4 tracks'), findsOneWidget);
    },
  );

  testWidgets('empty queue shows the empty state', (WidgetTester tester) async {
    await _pumpUpNext(
      tester,
      snapshot: testSnapshot(seq: 1),
      playNext: const <Track>[],
      source: const <Track>[],
    );
    expect(find.text('Nothing in the queue'), findsOneWidget);
    expect(find.text('Play something from your library'), findsOneWidget);
  });

  testWidgets('tap and Enter jump to the row', (WidgetTester tester) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);

    await tester.tap(find.text('User One'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'jumpToQueue'), hasLength(1));
    expect(_calls(bridge, 'jumpToQueue').single.argument, <String, Object>{
      'section': 'playNext',
      'index': 0,
    });

    _focusRow(tester, const QueueRef(section: QueueSection.playNext, index: 0));
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'jumpToQueue'), hasLength(2));
  });

  testWidgets('drag reorders within Play next and shows move Undo', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpUpNext(
      tester,
    );

    expect(find.byIcon(AzuroseIcons.dragIndicator), findsNothing);
    expect(find.byIcon(AzuroseIcons.delete), findsNothing);

    final double rowHeight =
        tester.getCenter(find.text('User Two')).dy -
        tester.getCenter(find.text('User One')).dy;
    await _dragDownBy(
      tester,
      _rowFor(const QueueRef(section: QueueSection.playNext, index: 0)),
      rowHeight * 0.6,
    );

    final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
    expect(moves, hasLength(1));
    expect(moves.single.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 0,
      'toSection': 'playNext',
      'toIndex': 1,
    });
    // No Undo snackbar before the engine arms its slot.
    expect(container.read(actionSnackBarProvider).current.value, isNull);
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.moveInQueue,
          token: 7,
          expiresAtMs: 1000,
        ),
      ),
    );
    await tester.pumpAndSettle();
    final SnackMessage? shown = container
        .read(actionSnackBarProvider)
        .current
        .value;
    expect(shown, isNotNull);
    expect(shown!.actionLabel, 'Undo');
    expect(shown.undoToken, 7);
    shown.onAction!();
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'undo').single.argument, 7);
  });

  testWidgets('drag across sections moves into the source', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);

    final TestGesture gesture = await tester.startGesture(
      tester.getCenter(
        _rowFor(const QueueRef(section: QueueSection.playNext, index: 0)),
      ),
    );
    await tester.pump(const Duration(milliseconds: 600));
    // Past the source header, onto the first source row.
    await gesture.moveBy(const Offset(0, 320));
    await tester.pump();
    await gesture.up();
    await tester.pumpAndSettle();

    final List<BridgeCall> moves = _calls(bridge, 'moveInQueue');
    expect(moves, hasLength(1));
    expect(moves.single.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 0,
      'toSection': 'source',
      // Dropping onto Source Three's centre lands in the gap after it:
      // cross-section insertion indices are not decremented.
      'toIndex': 3,
    });
  });

  testWidgets('Ctrl-click multi-select removes selected rows', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.tap(find.text('User One'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Source Four'));
    await tester.pumpAndSettle();
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.text('2 selected'), findsOneWidget);
    await tester.tap(find.text('Remove'));
    await tester.pumpAndSettle();

    final List<BridgeCall> removes = _calls(bridge, 'removeFromQueue');
    expect(removes, hasLength(2));
    expect(removes[0].argument, <String, Object>{
      'section': 'playNext',
      'index': 0,
    });
    expect(removes[1].argument, <String, Object>{
      'section': 'source',
      'index': 3,
    });
    expect(bridge.playNextQueueTracks, hasLength(1));
    expect(bridge.sourceQueueTracks, hasLength(3));
  });

  testWidgets('row menu remove flows to the Undo snackbar', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpUpNext(
      tester,
    );

    await tester.tap(
      find.descendant(
        of: find.byKey(
          const ValueKey<QueueRef>(
            QueueRef(section: QueueSection.playNext, index: 1),
          ),
        ),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove from queue'));
    await tester.pumpAndSettle();

    expect(_calls(bridge, 'removeFromQueue'), hasLength(1));
    expect(container.read(actionSnackBarProvider).current.value, isNull);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 42,
          expiresAtMs: 1000,
        ),
      ),
    );
    await tester.pumpAndSettle();
    final SnackMessage? shown = container
        .read(actionSnackBarProvider)
        .current
        .value;
    expect(shown?.text, contains('User Two'));
    expect(shown?.actionLabel, 'Undo');
    shown!.onAction!();
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'undo').single.argument, 42);
  });

  testWidgets('row menu Add to playlist opens the picker for that row', (
    WidgetTester tester,
  ) async {
    await _pumpUpNext(tester);

    await tester.tap(
      find.descendant(
        of: find.byKey(
          const ValueKey<QueueRef>(
            QueueRef(section: QueueSection.playNext, index: 1),
          ),
        ),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add to playlist…'));
    await tester.pumpAndSettle();

    final AddToPlaylistPicker picker = tester.widget<AddToPlaylistPicker>(
      find.byType(AddToPlaylistPicker),
    );
    expect(picker.trackKeys, <String>[
      '/music/user-two.flac',
    ], reason: 'the queue row menu adds that row, not the current track');
  });

  testWidgets('Play next header Clear clears only the user section', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    await tester.tap(find.text('Clear'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'clearQueue').single.argument, 'playNext');
  });

  testWidgets('pane menu Clear queue sends upcoming', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    await tester.tap(find.byTooltip('Queue options'));
    await tester.pumpAndSettle();
    expect(find.text('Clear play next'), findsOneWidget);
    expect(find.text('Save queue as playlist…'), findsOneWidget);
    await tester.tap(find.text('Clear queue'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'clearQueue').single.argument, 'upcoming');
  });

  testWidgets('Now playing menu Play next uses the Track catalogue', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpUpNext(
      tester,
    );
    await tester.tap(
      find.descendant(
        of: find.byKey(const ValueKey<String>('now-playing')),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Play next'));
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'insertPlayNext'), hasLength(1));
    expect(
      container.read(actionSnackBarProvider).current.value?.text,
      'Plays next',
    );
  });

  testWidgets('Save queue as playlist dialog saves current-first ids', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpUpNext(
      tester,
    );

    expect(find.text('Save as playlist'), findsNothing);
    await tester.tap(find.byIcon(AzuroseIcons.settings));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Save queue as playlist…'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsOneWidget);
    final TextField field = tester.widget(find.byType(TextField));
    expect(field.controller!.text, startsWith('Queue · '));

    await tester.enterText(find.byType(TextField), 'Road Mix');
    await tester.tap(find.widgetWithText(FilledButton, 'Save'));
    await tester.pumpAndSettle();

    expect(bridge.createdPlaylists, hasLength(1));
    expect(bridge.createdPlaylists.single.name, 'Road Mix');
    expect(bridge.createdPlaylists.single.trackIds, <String>[
      '/music/source-two.flac',
      '/music/user-one.flac',
      '/music/user-two.flac',
      '/music/source-three.flac',
      '/music/source-four.flac',
    ]);
    expect(
      container.read(actionSnackBarProvider).current.value?.text,
      'Saved “Road Mix”',
    );
  });

  testWidgets('Delete key removes the focused row; Alt+Down moves it', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);

    _focusRow(tester, const QueueRef(section: QueueSection.playNext, index: 0));
    await tester.pump();
    bridge.calls.clear();

    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'moveInQueue').single.argument, <String, Object>{
      'fromSection': 'playNext',
      'fromIndex': 0,
      'toSection': 'playNext',
      'toIndex': 1,
    });

    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'removeFromQueue').single.argument, <String, Object>{
      'section': 'playNext',
      'index': 0,
    });
  });

  testWidgets('no Play next header when the section has nothing upcoming', (
    WidgetTester tester,
  ) async {
    // The only upcoming user track is the one playing (last in section).
    final Track playing = _playNextTracks[1];
    await _pumpUpNext(
      tester,
      snapshot: testSnapshot(
        seq: 1,
        current: playing,
        playing: true,
        durationS: 180,
        queue: const QueueState(
          revision: 1,
          playNextLen: 2,
          sourceLen: 2,
          playNextPos: 2,
          shuffle: false,
          repeat: RepeatMode.off,
          canNext: true,
          canPrevious: true,
          sourceTitle: 'Afterglow',
          sourceCursor: 0,
          upcomingSourceStart: 0,
          currentRef: QueueRef(section: QueueSection.playNext, index: 1),
        ),
      ),
    );
    expect(find.text('User Two'), findsOneWidget); // Now playing row.
    expect(find.textContaining('Play next ·'), findsNothing);
    expect(find.text('Source Three'), findsOneWidget);
  });

  testWidgets('Save is not offered on an all-played queue', (
    WidgetTester tester,
  ) async {
    await _pumpUpNext(
      tester,
      snapshot: testSnapshot(
        seq: 1,
        queue: const QueueState(
          revision: 1,
          playNextLen: 0,
          sourceLen: 2,
          playNextPos: 0,
          shuffle: false,
          repeat: RepeatMode.off,
          canNext: false,
          canPrevious: false,
          sourceTitle: 'Afterglow',
          sourceCursor: 1,
          upcomingSourceStart: 2,
        ),
      ),
      playNext: const <Track>[],
      source: _sourceTracks.sublist(0, 2),
    );
    await tester.tap(find.byTooltip('Queue options'));
    await tester.pumpAndSettle();
    expect(find.text('Save queue as playlist…'), findsNothing);
  });

  testWidgets('an untitled source event clears the previous source title', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    expect(find.text('Next from Afterglow · 2 of 4'), findsOneWidget);

    // The engine now always carries a source summary; an untitled one
    // (e.g. an opened audio file) is authoritative, not inherited.
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        queue: QueueState(
          revision: 2,
          playNextLen: 2,
          sourceLen: 4,
          playNextPos: 0,
          shuffle: false,
          repeat: RepeatMode.off,
          canNext: true,
          canPrevious: true,
          sourceKnown: true,
          upcomingSourceStart: 2,
          currentRef: QueueRef(section: QueueSection.source, index: 1),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Next from Afterglow · 2 of 4'), findsNothing);
    expect(find.text('Next up'), findsOneWidget);
  });

  testWidgets('heading count follows upcomingSourceStart after k == 0 drag', (
    WidgetTester tester,
  ) async {
    // Playing source track 0 was dragged into Play next: boundary 0, both
    // remaining source rows list as upcoming, heading reads played = 0.
    await _pumpUpNext(
      tester,
      snapshot: testSnapshot(
        seq: 1,
        current: _playNextTracks[0],
        playing: true,
        durationS: 180,
        queue: const QueueState(
          revision: 1,
          playNextLen: 1,
          sourceLen: 2,
          playNextPos: 1,
          shuffle: false,
          repeat: RepeatMode.off,
          canNext: true,
          canPrevious: false,
          sourceTitle: 'Afterglow',
          sourceCursor: 0,
          upcomingSourceStart: 0,
          currentRef: QueueRef(section: QueueSection.playNext, index: 0),
        ),
      ),
      playNext: <Track>[_playNextTracks[0]],
      source: _sourceTracks.sublist(2),
    );
    expect(find.text('Next from Afterglow · 0 of 2'), findsOneWidget);
    expect(find.text('Source Three'), findsOneWidget);
    expect(find.text('Source Four'), findsOneWidget);
  });

  testWidgets('Delete with a row-menu item focused does not remove', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    await tester.tap(
      find.descendant(
        of: find.byKey(
          const ValueKey<QueueRef>(
            QueueRef(section: QueueSection.playNext, index: 0),
          ),
        ),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Play now'), findsOneWidget);
    // Move focus onto a menu item, then press Delete: the key belongs to
    // the menu, not the row behind it.
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'removeFromQueue'), isEmpty);
  });

  testWidgets('Delete right after opening the row menu by ⋮ does not remove', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    await tester.tap(
      find.descendant(
        of: find.byKey(
          const ValueKey<QueueRef>(
            QueueRef(section: QueueSection.playNext, index: 0),
          ),
        ),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Play now'), findsOneWidget);
    bridge.calls.clear();
    // Focus sits on the open menu's scope (no item focused yet): the key
    // belongs to the menu, not the row behind it (WP5.4 review round 3).
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'removeFromQueue'), isEmpty);
  });

  testWidgets('Alt+Down with the row menu open does not move the row', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    await tester.tap(
      find.descendant(
        of: find.byKey(
          const ValueKey<QueueRef>(
            QueueRef(section: QueueSection.playNext, index: 0),
          ),
        ),
        matching: find.byIcon(AzuroseIcons.moreVert),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Play now'), findsOneWidget);
    bridge.calls.clear();
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'moveInQueue'), isEmpty);
  });

  testWidgets(
    'Delete with the row menu opened by right-click does not remove',
    (WidgetTester tester) async {
      final (FakeBridge bridge, _) = await _pumpUpNext(tester);
      await tester.tap(
        find.descendant(
          of: find.byKey(
            const ValueKey<QueueRef>(
              QueueRef(section: QueueSection.playNext, index: 0),
            ),
          ),
          matching: find.byType(ListTile),
        ),
        buttons: kSecondaryButton,
      );
      await tester.pumpAndSettle();
      expect(find.text('Play now'), findsOneWidget);
      bridge.calls.clear();
      await tester.sendKeyEvent(LogicalKeyboardKey.delete);
      await tester.pumpAndSettle();
      expect(_calls(bridge, 'removeFromQueue'), isEmpty);
    },
  );

  testWidgets('Delete with the row menu opened by Shift+F10 does not remove', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    _focusRow(tester, const QueueRef(section: QueueSection.playNext, index: 0));
    await tester.pump();
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.f10);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();
    expect(find.text('Play now'), findsOneWidget);
    bridge.calls.clear();
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await tester.pumpAndSettle();
    expect(_calls(bridge, 'removeFromQueue'), isEmpty);
  });

  testWidgets('saveAsPlaylist reports failure instead of throwing', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, ProviderContainer container) = await _pumpUpNext(
      tester,
    );
    bridge.queuePageError = StateError('engine closed');
    final bool saved = await container
        .read(queuePaneProvider.notifier)
        .saveAsPlaylist('Mix', 'Saved “Mix”');
    expect(saved, isFalse);
    expect(bridge.createdPlaylists, isEmpty);
  });

  testWidgets(
    'Ctrl+P on a focused queue row opens AddToPlaylistPicker for that row',
    (WidgetTester tester) async {
      await _pumpUpNext(tester);
      _focusRow(
        tester,
        const QueueRef(section: QueueSection.playNext, index: 0),
      );
      await tester.pump();

      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyP);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await tester.pumpAndSettle();

      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      expect(
        tester
            .widget<AddToPlaylistPicker>(find.byType(AddToPlaylistPicker))
            .trackKeys,
        <String>[_playNextTracks[0].key],
      );
    },
  );

  testWidgets('upcoming queue rows load and display track cover thumbnails', (
    WidgetTester tester,
  ) async {
    final (FakeBridge bridge, _) = await _pumpUpNext(tester);
    bridge.coverPaths[_playNextTracks[0].key] = '/cache/user-one.jpg';
    bridge.coverPaths[_sourceTracks[2].key] = '/cache/source-three.jpg';

    // Re-pump with a fresh container so the cover cache fetches the stubbed paths.
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    await tester.pumpWidget(
      UncontrolledProviderScope(
        container: container,
        child: MaterialApp(
          theme: ThemeData(
            colorScheme: ColorScheme.fromSeed(
              seedColor: const Color(0xFF6750A4),
            ),
            useMaterial3: true,
          ),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: const Scaffold(body: SizedBox(width: 360, child: UpNextTab())),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final Finder userRow = find.byKey(
      const ValueKey<QueueRef>(
        QueueRef(section: QueueSection.playNext, index: 0),
      ),
    );
    final Finder sourceRow = find.byKey(
      const ValueKey<QueueRef>(
        QueueRef(section: QueueSection.source, index: 2),
      ),
    );
    expect(
      find.descendant(of: userRow, matching: find.byType(Image)),
      findsOneWidget,
    );
    expect(
      find.descendant(of: sourceRow, matching: find.byType(Image)),
      findsOneWidget,
    );
  });
}
