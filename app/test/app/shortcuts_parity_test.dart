/// The WP5.9 shortcut parity additions: volume, mute, shuffle, repeat, F5,
/// Ctrl+Q, Ctrl+Z, the Library tab keys, the `?` sheet's contents and the
/// modal guard that keeps tier-2 transport out of dialogs.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shortcuts/app_shortcuts.dart';
import 'package:azurose/app/shortcuts/shortcut_intents.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/settings/presentation/widgets/shortcuts_dialog.dart';
import 'package:azurose/features/tag_editor/presentation/widgets/tag_editor_dialog.dart'
    show TagEditorDialog;
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
// Hide the animation RepeatMode enum; the bridge model's is meant here.
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// Focuses the widget at [point] (or the `Focus` directly above it).
Future<void> _focusAt(WidgetTester tester, Finder point) async {
  Focus.of(tester.element(point)).requestFocus();
  await tester.pump();
}

/// The `GestureDetector` inside a Material control; `Focus.of` on it finds the control's `Focus`.
Finder _gestureIn(Finder control) =>
    find.descendant(of: control, matching: find.byType(GestureDetector)).first;

Future<void> _press(
  WidgetTester tester,
  LogicalKeyboardKey key, {
  bool control = false,
  bool shift = false,
  bool alt = false,
}) async {
  if (control) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  }
  if (shift) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (alt) {
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
  }
  await tester.sendKeyEvent(key);
  if (alt) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  }
  if (shift) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  }
  if (control) {
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  }
  await tester.pumpAndSettle();
}

List<BridgeCall> _calls(FakeBridge bridge, String name) => bridge.calls
    .where((BridgeCall call) => call.name == name)
    .toList(growable: false);

void main() {
  testWidgets('M mutes and K/J plus the arrows step the volume', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{
        testAlbum.key: <TrackRow>[testTrackRow],
      },
      snapshot: testSnapshot(
        current: testTrack,
        durationS: 240,
        audio: const AudioState(
          volume: 0.5,
          muted: false,
          isDirect: false,
          bitPerfectKind: BitPerfect.inactive,
        ),
      ),
    );

    await _press(tester, LogicalKeyboardKey.keyM);
    expect(_calls(bridge, 'toggleMute'), hasLength(1), reason: 'M (§9.2)');

    await _press(tester, LogicalKeyboardKey.keyK);
    await _press(tester, LogicalKeyboardKey.arrowUp);
    final List<BridgeCall> up = _calls(bridge, 'setVolume');
    expect(up, hasLength(2), reason: 'K and ↑ are tier 1');
    expect(up.first.argument, closeTo(9 / 15, 1e-9));
    expect(up.last.argument, closeTo(9 / 15, 1e-9));

    await _press(tester, LogicalKeyboardKey.keyJ);
    await _press(tester, LogicalKeyboardKey.arrowDown);
    final List<BridgeCall> down = _calls(bridge, 'setVolume');
    expect(down, hasLength(4));
    expect(down[2].argument, closeTo(7 / 15, 1e-9));
    expect(down[3].argument, closeTo(7 / 15, 1e-9));

    // Ctrl+↑ / Ctrl+↓ are tier 2 and work from a focused card.
    final Finder card = find.byType(AlbumCard);
    await _focusAt(tester, _gestureIn(card));
    await _press(tester, LogicalKeyboardKey.arrowUp, control: true);
    await _press(tester, LogicalKeyboardKey.arrowDown, control: true);
    expect(_calls(bridge, 'setVolume'), hasLength(6));
  });

  testWidgets('a focused text field keeps the volume keys and mute', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    await _press(tester, LogicalKeyboardKey.keyF, control: true);
    expect(find.byType(SearchPage), findsOneWidget);

    await _press(tester, LogicalKeyboardKey.keyM);
    await _press(tester, LogicalKeyboardKey.keyK);
    await _press(tester, LogicalKeyboardKey.arrowUp);
    await _press(tester, LogicalKeyboardKey.arrowUp, control: true);

    expect(_calls(bridge, 'toggleMute'), isEmpty);
    expect(_calls(bridge, 'setVolume'), isEmpty);
  });

  testWidgets('Ctrl+S shuffles and Ctrl+R cycles repeat from a list', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.keyS, control: true);
    await _press(tester, LogicalKeyboardKey.keyR, control: true);

    expect(_calls(bridge, 'toggleShuffle'), hasLength(1));
    expect(_calls(bridge, 'cycleRepeat'), hasLength(1));
  });

  testWidgets('F5 rescans the library unless a text field owns the key', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.f5);
    expect(_calls(bridge, 'rescanLibrary'), hasLength(1));

    await _press(tester, LogicalKeyboardKey.keyF, control: true);
    await _press(tester, LogicalKeyboardKey.f5);
    expect(
      _calls(bridge, 'rescanLibrary'),
      hasLength(1),
      reason: 'a text field keeps F5 (UX_SPEC §9.1 rule 1)',
    );
  });

  testWidgets('Ctrl+Q sends the clean shutdown command', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.keyQ, control: true);

    expect(_calls(bridge, 'shutdown'), hasLength(1));
  });

  testWidgets('Ctrl+Z applies only the live undo token', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.keyZ, control: true);
    expect(_calls(bridge, 'undo'), isEmpty, reason: 'no live undo slot yet');

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        undo: UndoAvailable(
          kind: UndoKind.removeFromQueue,
          token: 7,
          expiresAtMs: 8000,
        ),
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, LogicalKeyboardKey.keyZ, control: true);

    expect(_calls(bridge, 'undo'), hasLength(1));
    expect(_calls(bridge, 'undo').single.argument, 7);
  });

  testWidgets('desktop Ctrl+1…5 follows the rail order with YT Music', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1440, 900),
      snapshot: testSnapshot(ytmCompiled: true),
      settings: AppSettings.defaults().copyWith(ytmEnabled: true),
    );
    await tester.pumpAndSettle();
    final NavigationRail rail = tester.widget(find.byType(NavigationRail));
    expect(rail.destinations, hasLength(5));
    expect(
      find.descendant(
        of: find.byType(NavigationRail),
        matching: find.text('YT Music'),
      ),
      findsOneWidget,
    );
    String path() =>
        containerOf(tester)
            .read(routerProvider)
            .routerDelegate
            .currentConfiguration
            .uri
            .path;

    await _press(tester, LogicalKeyboardKey.digit3, control: true);
    expect(path(), '/ytm');
    await _press(tester, LogicalKeyboardKey.digit4, control: true);
    expect(path(), '/stats');
    await _press(tester, LogicalKeyboardKey.digit5, control: true);
    expect(path(), '/settings');
    await _press(tester, LogicalKeyboardKey.digit2, control: true);
    expect(path(), '/playlists');
    await _press(tester, LogicalKeyboardKey.digit1, control: true);
    expect(path(), '/library');
  });

  testWidgets('Alt+1…3 switch the Library tabs, even after a local tap', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    TabController controller() =>
        tester.widget<TabBar>(find.byType(TabBar)).controller!;

    await _press(tester, LogicalKeyboardKey.digit2, alt: true);
    expect(controller().index, 1, reason: 'Alt+2 selects Artists');

    // A local tap moves the controller but never rewrites the URL; Alt+1 must
    // still reach the tab through the shared request (review round 1).
    await tester.tap(find.text('Tracks'));
    await tester.pumpAndSettle();
    expect(controller().index, 2);
    await _press(tester, LogicalKeyboardKey.digit1, alt: true);
    expect(controller().index, 0, reason: 'Alt+1 selects Albums after a tap');

    await _press(tester, LogicalKeyboardKey.digit3, alt: true);
    expect(controller().index, 2, reason: 'Alt+3 selects Tracks');
  });

  testWidgets('Alt+1…3 do nothing on a detail route or the player route', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{
        testAlbum.key: <TrackRow>[testTrackRow],
      },
    );

    await tester.tap(find.byType(AlbumCard));
    await tester.pumpAndSettle();
    expect(find.byType(AlbumDetailPage), findsOneWidget);

    await _press(tester, LogicalKeyboardKey.digit2, alt: true);
    expect(
      find.byType(AlbumDetailPage),
      findsOneWidget,
      reason: 'Alt+2 on /library/albums/:key never navigates',
    );

    containerOf(tester).read(routerProvider).go(PlayerRoutes.fullPlayer);
    await tester.pumpAndSettle();
    expect(find.byType(FullPlayerPage), findsOneWidget);

    await _press(tester, LogicalKeyboardKey.digit1, alt: true);
    expect(
      find.byType(FullPlayerPage),
      findsOneWidget,
      reason: 'Alt+1 on /player never navigates',
    );
  });

  testWidgets('the ? sheet lists the implemented map and no phantom keys', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    expect(
      AppShortcuts.bindings[const CharacterActivator('?')],
      isA<ShowShortcutsIntent>(),
      reason: '? (Shift+/) is bound to the O10 sheet',
    );
    // A real Shift+/ key event, with the character the platform reports.
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    await tester.sendKeyEvent(
      LogicalKeyboardKey.slash,
      character: '?',
      physicalKey: PhysicalKeyboardKey.slash,
    );
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
    await tester.pumpAndSettle();
    expect(find.byType(ShortcutsDialog), findsOneWidget);

    Finder search() => find.descendant(
      of: find.byType(ShortcutsDialog),
      matching: find.byType(TextField),
    );
    await tester.enterText(search(), 'rescan');
    await tester.pumpAndSettle();
    expect(find.text('Rescan the library'), findsOneWidget);

    await tester.enterText(search(), 'quit');
    await tester.pumpAndSettle();
    expect(find.text('Quit'), findsOneWidget);

    await tester.enterText(search(), 'mini');
    await tester.pumpAndSettle();
    expect(
      find.text('Toggle the mini player'),
      findsOneWidget,
      reason: 'Ctrl+M is bound and listed in the shortcuts table (WP5.20b)',
    );

    await tester.enterText(search(), 'F6');
    await tester.pumpAndSettle();
    expect(
      find.text('No matching shortcuts'),
      findsOneWidget,
      reason: 'F6 region focus is not implemented yet',
    );

    await tester.enterText(search(), 'F2');
    await tester.pumpAndSettle();
    expect(
      find.text('No matching shortcuts'),
      findsOneWidget,
      reason: 'F2 playlist rename is not wired yet',
    );
  });

  testWidgets('an open modal dialog keeps the tier-2 transport', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    showDialog<void>(
      context: tester.element(find.byType(Scaffold).first),
      builder: (BuildContext context) => const AlertDialog(title: Text('x')),
    );
    await tester.pumpAndSettle();

    await _press(tester, LogicalKeyboardKey.space, control: true);
    await _press(tester, LogicalKeyboardKey.keyS, control: true);

    expect(_calls(bridge, 'togglePlayPause'), isEmpty);
    expect(_calls(bridge, 'toggleShuffle'), isEmpty);
  });

  group('catalogue chords fall back to the current track (§9.3, WP5.15b)', () {
    testWidgets('Ctrl+L toggles the current track in Favorites', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(current: testTrack, durationS: 240),
      );

      await _press(tester, LogicalKeyboardKey.keyL, control: true);

      expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
        testTrack.key,
      ], reason: 'nothing has focus, so the loaded track is the target');
    });

    testWidgets('Ctrl+P opens the picker for the current track', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(current: testTrack, durationS: 240),
      );

      await _press(tester, LogicalKeyboardKey.keyP, control: true);

      expect(find.byType(AddToPlaylistPicker), findsOneWidget);
      expect(
        tester
            .widget<AddToPlaylistPicker>(find.byType(AddToPlaylistPicker))
            .trackKeys,
        <String>[testTrack.key],
      );
    });

    testWidgets('Ctrl+E opens the tag editor for the current track', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(current: testTrack, durationS: 240),
      );

      await _press(tester, LogicalKeyboardKey.keyE, control: true);

      expect(find.byType(TagEditorDialog), findsOneWidget);
    });

    testWidgets('a focused catalogue row wins over the fallback', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(current: testTrack, durationS: 240),
        libraryTracks: <TrackRow>[
          const TrackRow(
            key: '/music/row.flac',
            title: 'Row Track',
            artist: 'Artist',
            album: 'Album',
            durationS: 120,
            trackNumber: 1,
            discNumber: 1,
          ),
        ],
      );
      await tester.tap(find.text('Tracks'));
      await tester.pumpAndSettle();

      Focus.of(tester.element(find.text('Row Track'))).requestFocus();
      await tester.pump();
      await _press(tester, LogicalKeyboardKey.keyL, control: true);

      expect(_calls(bridge, 'toggleLikeTracks').single.argument, <String>[
        '/music/row.flac',
      ], reason: 'the focused row consumes Ctrl+L before the global fallback');
    });

    testWidgets('the fallback stays quiet without a current track', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
      );

      await _press(tester, LogicalKeyboardKey.keyL, control: true);
      await _press(tester, LogicalKeyboardKey.keyP, control: true);

      expect(_calls(bridge, 'toggleLikeTracks'), isEmpty);
      expect(find.byType(AddToPlaylistPicker), findsNothing);
    });
  });
}
