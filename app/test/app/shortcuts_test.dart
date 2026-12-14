/// The global keyboard map (UX_SPEC §9): the transport arrows, `/`, Ctrl+F and the text-field
/// rule that keeps typing out of the transport.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose_ui/widgets/album_card.dart';
import 'package:azurose/features/search/application/search_focus_controller.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
// Hide the animation RepeatMode enum; the bridge model's is meant here.
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// Focuses the widget at [point] (or the `Focus` directly above it), so a test can stand in for a
/// user who tabbed or clicked their way there.
Future<void> _focusAt(WidgetTester tester, Finder point) async {
  Focus.of(tester.element(point)).requestFocus();
  await tester.pump();
  expect(
    FocusManager.instance.primaryFocus?.context,
    isNotNull,
    reason: 'the test focused a widget',
  );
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
  testWidgets('Space toggles playback from the shell', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.space);

    expect(_calls(bridge, 'togglePlayPause'), hasLength(1));
  });

  testWidgets('the plain and Ctrl arrow keys reach the transport', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await _press(tester, LogicalKeyboardKey.arrowRight);
    expect(_calls(bridge, 'next'), hasLength(1), reason: '→ is tier 1');

    await _press(tester, LogicalKeyboardKey.arrowLeft);
    expect(_calls(bridge, 'previous'), hasLength(1), reason: '← is tier 1');

    await _press(tester, LogicalKeyboardKey.arrowRight, control: true);
    expect(_calls(bridge, 'next'), hasLength(2), reason: 'Ctrl+→ is tier 2');

    await _press(tester, LogicalKeyboardKey.arrowLeft, control: true);
    expect(
      _calls(bridge, 'previous'),
      hasLength(2),
      reason: 'Ctrl+← is tier 2',
    );
  });

  testWidgets('Shift+arrow seeks instead of skipping', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );

    await _press(tester, LogicalKeyboardKey.arrowRight, shift: true);

    expect(_calls(bridge, 'next'), isEmpty);
    expect(_calls(bridge, 'seek'), hasLength(1));
  });

  testWidgets('the plain slash opens Search', (WidgetTester tester) async {
    await pumpApp(tester, size: const Size(1000, 800));

    await _press(tester, LogicalKeyboardKey.slash);

    expect(find.byType(SearchPage), findsOneWidget);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      'title-search',
      reason: 'wide desktop: the title-bar field owns search focus (§2.5)',
    );
  });

  testWidgets(
    'a focused button keeps its own Space and loses the tier-1 arrows',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(
          current: testTrack,
          durationS: 240,
          // The Next button is disabled at the end of the queue (WP5.1).
          queue: const QueueState(
            revision: 1,
            playNextLen: 0,
            sourceLen: 2,
            playNextPos: 0,
            shuffle: false,
            repeat: RepeatMode.off,
            canNext: true,
            canPrevious: false,
          ),
        ),
      );
      final Finder nextButton = find.ancestor(
        of: find.byIcon(AzuroseIcons.skipNext),
        matching: find.byType(IconButton),
      );
      await _focusAt(tester, _gestureIn(nextButton));

      await _press(tester, LogicalKeyboardKey.space);
      expect(
        _calls(bridge, 'next'),
        hasLength(1),
        reason: 'Space activates the focused button, not the transport',
      );
      expect(_calls(bridge, 'togglePlayPause'), isEmpty);

      await _press(tester, LogicalKeyboardKey.arrowRight);
      expect(
        _calls(bridge, 'next'),
        hasLength(1),
        reason: 'plain → is tier 1 and must not skip from a focused control',
      );

      await _press(tester, LogicalKeyboardKey.arrowRight, control: true);
      expect(
        _calls(bridge, 'next'),
        hasLength(2),
        reason: 'Ctrl+→ is tier 2 and always works',
      );
    },
  );

  testWidgets(
    'a focused card keeps Space (selection) and tier-1 transport keys',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        albums: <AlbumSummary>[testAlbum],
        albumTracks: <String, List<TrackRow>>{
          testAlbum.key: <TrackRow>[testTrackRow],
        },
      );
      final Finder card = find.byType(AlbumCard);
      await _focusAt(tester, _gestureIn(card));

      await _press(tester, LogicalKeyboardKey.arrowRight, shift: true);
      await _press(tester, LogicalKeyboardKey.arrowRight);
      expect(_calls(bridge, 'next'), isEmpty);
      expect(_calls(bridge, 'seek'), isEmpty);

      // Plain → may move focus through the default traversal; put it back on the card before
      // checking that Space toggles selection on the focused card (UX_SPEC §9.3), not the
      // global transport. WP5.2 wires card Space to selection; Alt+Enter opens (next test).
      await _focusAt(tester, _gestureIn(card));
      await _press(tester, LogicalKeyboardKey.space);
      expect(_calls(bridge, 'togglePlayPause'), isEmpty);
      expect(find.text('1 selected'), findsOneWidget);
      expect(find.byType(AlbumDetailPage), findsNothing);
    },
  );

  testWidgets('Enter plays a focused album card and Alt+Enter opens it', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: <AlbumSummary>[testAlbum],
      albumTracks: <String, List<TrackRow>>{
        testAlbum.key: <TrackRow>[testTrackRow],
      },
    );
    Future<void> focusCard() =>
        _focusAt(tester, _gestureIn(find.byType(AlbumCard)));

    await focusCard();
    await _press(tester, LogicalKeyboardKey.enter);
    final List<BridgeCall> plays = _calls(bridge, 'playAlbum');
    expect(plays, hasLength(1));
    expect(plays.single.argument, testAlbum.key);
    expect(find.byType(AlbumDetailPage), findsNothing);

    await focusCard();
    await _press(tester, LogicalKeyboardKey.enter, alt: true);
    await tester.pumpAndSettle();
    expect(find.byType(AlbumDetailPage), findsOneWidget);
    expect(
      tester.widget<AlbumDetailPage>(find.byType(AlbumDetailPage)).albumKey,
      testAlbum.key,
    );
  });

  testWidgets('typing keeps the transport, Space and slash out of the shell', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );
    await _press(tester, LogicalKeyboardKey.keyF, control: true);
    expect(find.byType(SearchPage), findsOneWidget);
    final int requests = containerOf(tester).read(searchFocusProvider);

    await _press(tester, LogicalKeyboardKey.slash);
    await _press(tester, LogicalKeyboardKey.arrowRight);
    await _press(tester, LogicalKeyboardKey.arrowLeft);
    await _press(tester, LogicalKeyboardKey.space);

    expect(
      containerOf(tester).read(searchFocusProvider),
      requests,
      reason: '`/` must not fire while the search field has focus',
    );
    expect(_calls(bridge, 'next'), isEmpty);
    expect(_calls(bridge, 'previous'), isEmpty);
    expect(_calls(bridge, 'togglePlayPause'), isEmpty);
    expect(
      FocusManager.instance.primaryFocus?.debugLabel,
      'title-search',
      reason: 'the title-bar field keeps the focus (§2.5, review I4)',
    );

    // Tier-2 transport stops at a text field (UX_SPEC §9.1 rule 2): Ctrl+←/→ move by word there.
    await _press(tester, LogicalKeyboardKey.space, control: true);
    await _press(tester, LogicalKeyboardKey.arrowRight, control: true);
    await _press(tester, LogicalKeyboardKey.arrowLeft, control: true);
    expect(_calls(bridge, 'togglePlayPause'), isEmpty);
    expect(_calls(bridge, 'next'), isEmpty);
    expect(_calls(bridge, 'previous'), isEmpty);

    // Ctrl+Shift+→ is word selection in a text field, not a seek.
    await _press(
      tester,
      LogicalKeyboardKey.arrowRight,
      control: true,
      shift: true,
    );
    expect(_calls(bridge, 'seek'), isEmpty);

    // Ctrl+F is tier 2 and still works from inside the field. At wide
    // desktop width it re-focuses the title-bar field directly (review
    // WP5.1 I4): the Search page's compact-field counter does not move.
    await _press(tester, LogicalKeyboardKey.keyF, control: true);
    expect(containerOf(tester).read(searchFocusProvider), requests);
    expect(FocusManager.instance.primaryFocus?.debugLabel, 'title-search');
  });
}
