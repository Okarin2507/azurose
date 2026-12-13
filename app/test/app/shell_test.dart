/// Shell tests (WP5.1): the borderless title bar and its window channel, the
/// supporting-pane host (inline, overlay, Q/L/Esc), and the Large rail's
/// collapse behaviour (UX-D2, UX-D30).
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/app/shell/supporting_pane.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' hide RepeatMode;

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// A snapshot with a current track, so the player bar (and its Q/L buttons)
/// is on screen.
AppSnapshot _playing() =>
    testSnapshot(current: testTrack, playing: true, durationS: 240);

Finder _inTitleBar(Finder matching) =>
    find.descendant(of: find.byType(TitleBar), matching: matching);

Finder _inRail(Finder matching) =>
    find.descendant(of: find.byType(NavigationRail), matching: matching);

Future<void> _pressKey(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyDownEvent(key);
  await tester.sendKeyUpEvent(key);
  await tester.pumpAndSettle();
}

void main() {
  group('title bar', () {
    testWidgets('desktop compact keeps window buttons but no search field', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(500, 800), snapshot: _playing());

      expect(find.byType(TitleBar), findsOneWidget);
      expect(_inTitleBar(find.byType(SearchBar)), findsNothing);
      expect(_inTitleBar(find.byIcon(AzuroseIcons.minimize)), findsOneWidget);
      expect(_inTitleBar(find.byIcon(AzuroseIcons.maximize)), findsOneWidget);
      expect(_inTitleBar(find.byIcon(AzuroseIcons.close)), findsOneWidget);
    });

    testWidgets('wide windows carry the title-bar search field', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      expect(_inTitleBar(find.byType(SearchBar)), findsOneWidget);
      expect(_inTitleBar(find.text('Azurose')), findsOneWidget);
    });

    testWidgets('tapping the title search field opens Search', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      await tester.tap(_inTitleBar(find.byType(SearchBar)));
      await tester.pumpAndSettle();

      expect(find.byType(SearchPage), findsOneWidget);
      // The rail highlights Search too (UX_SPEC §2.5).
      final NavigationRail rail = tester.widget(find.byType(NavigationRail));
      expect(rail.selectedIndex, 2);
    });

    testWidgets('window buttons drive the azurose/window channel', (
      WidgetTester tester,
    ) async {
      final List<MethodCall> calls = <MethodCall>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        const MethodChannel('azurose/window'),
        (MethodCall call) async {
          calls.add(call);
          return call.method == 'isMaximized' ? true : null;
        },
      );
      addTearDown(
        () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          const MethodChannel('azurose/window'),
          null,
        ),
      );

      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      await tester.pumpAndSettle();

      // The runner reported maximised at startup: restore glyph, not maximise.
      expect(_inTitleBar(find.byIcon(AzuroseIcons.filterNone)), findsOneWidget);
      expect(_inTitleBar(find.byIcon(AzuroseIcons.maximize)), findsNothing);

      await tester.tap(_inTitleBar(find.byIcon(AzuroseIcons.minimize)));
      await tester.pumpAndSettle();
      await tester.tap(_inTitleBar(find.byIcon(AzuroseIcons.filterNone)));
      await tester.pumpAndSettle();

      expect(
        calls.map((MethodCall call) => call.method),
        containsAll(<String>['isMaximized', 'minimize', 'toggleMaximized']),
      );
    });

    testWidgets('a native windowStateChanged swaps the glyph', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      await tester.pumpAndSettle();
      expect(_inTitleBar(find.byIcon(AzuroseIcons.maximize)), findsOneWidget);

      await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
        'azurose/window',
        const StandardMethodCodec().encodeMethodCall(
          const MethodCall('windowStateChanged', <String, bool>{
            'maximized': true,
          }),
        ),
        (ByteData? _) {},
      );
      await tester.pumpAndSettle();

      expect(_inTitleBar(find.byIcon(AzuroseIcons.filterNone)), findsOneWidget);
      expect(_inTitleBar(find.byIcon(AzuroseIcons.maximize)), findsNothing);
    });
  });

  group('supporting pane', () {
    testWidgets('Q toggles Up next inline on wide windows', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      expect(find.byType(SupportingPane), findsNothing);

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(find.byType(SupportingPane), findsOneWidget);
      expect(find.text('Up next'), findsOneWidget);
      expect(find.text('Lyrics'), findsOneWidget);
      expect(
        containerOf(tester).read(supportingPaneProvider).tab,
        SupportingPaneTab.upNext,
      );

      // Q again closes (the tab already showing, §2.4 rule 3).
      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(find.byType(SupportingPane), findsNothing);
    });

    testWidgets('L opens the pane on Lyrics; Esc closes it', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      await _pressKey(tester, LogicalKeyboardKey.keyL);
      expect(find.byType(SupportingPane), findsOneWidget);
      expect(
        containerOf(tester).read(supportingPaneProvider).tab,
        SupportingPaneTab.lyrics,
      );

      await _pressKey(tester, LogicalKeyboardKey.escape);
      expect(find.byType(SupportingPane), findsNothing);
      // Esc never switches destination (§2.3).
      expect(find.byType(AppShell), findsOneWidget);
    });

    testWidgets('the pane overlays below 920 dp and the scrim closes it', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(900, 800), snapshot: _playing());

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(find.byType(SupportingPane), findsOneWidget);
      final Rect pane = tester.getRect(find.byType(SupportingPane));
      expect(pane.width, supportingPaneWidth);
      expect(pane.right, 900);

      await tester.tapAt(const Offset(450, 400));
      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsNothing);
    });

    testWidgets('the player bar Queue button toggles the pane', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      // The rail's Playlists item shares the glyph; scope to the player bar.
      final Finder queueButton = find.descendant(
        of: find.byType(PlayerBar),
        matching: find.byIcon(AzuroseIcons.queueMusic),
      );
      await tester.tap(queueButton);
      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsOneWidget);

      await tester.tap(queueButton);
      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsNothing);
    });
  });

  group('Large rail collapse (UX-D2, UX-D30)', () {
    testWidgets('the pane auto-collapses the extended rail, temporarily', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());

      NavigationRail rail = tester.widget(find.byType(NavigationRail));
      expect(rail.extended, isTrue);
      expect(tester.getSize(find.byType(NavigationRail)).width, 256);

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      rail = tester.widget(find.byType(NavigationRail));
      expect(rail.extended, isFalse, reason: 'pane open collapses the rail');
      // The collapsed rail is the Expanded labelled rail: content-sized
      // (official NavigationRail widens past its 80 dp minimum for the
      // longest label), but well under the 256 dp extended width.
      final double collapsedWidth = tester
          .getSize(find.byType(NavigationRail))
          .width;
      expect(collapsedWidth, lessThan(256));
      expect(collapsedWidth, greaterThanOrEqualTo(80));

      await _pressKey(tester, LogicalKeyboardKey.escape);
      rail = tester.widget(find.byType(NavigationRail));
      expect(
        rail.extended,
        isTrue,
        reason: 'closing the pane restores the extended rail',
      );
    });

    testWidgets('the rail menu button toggles the collapsed state', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());

      await tester.tap(_inRail(find.byIcon(AzuroseIcons.menu)));
      await tester.pumpAndSettle();
      NavigationRail rail = tester.widget(find.byType(NavigationRail));
      expect(rail.extended, isFalse);

      await tester.tap(_inRail(find.byIcon(AzuroseIcons.menu)));
      await tester.pumpAndSettle();
      rail = tester.widget(find.byType(NavigationRail));
      expect(rail.extended, isTrue);
    });
  });

  group('review fixes (WP5.1 I4/I5/I6)', () {
    testWidgets('typing in the title bar keeps focus there (wide)', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      final Finder titleSearch = _inTitleBar(find.byType(SearchBar));
      await tester.tap(titleSearch);
      await tester.pumpAndSettle();
      await tester.enterText(
        find.descendant(of: titleSearch, matching: find.byType(EditableText)),
        'focaccia',
      );
      await tester.pumpAndSettle();

      expect(find.byType(SearchPage), findsOneWidget);
      // The Search page carries no duplicate field on wide desktop (§2.5).
      expect(
        find.descendant(
          of: find.byType(SearchPage),
          matching: find.byType(SearchBar),
        ),
        findsNothing,
      );
      expect(
        FocusManager.instance.primaryFocus?.debugLabel,
        'title-search',
        reason: 'focus stays in the title-bar field (review I4)',
      );
      expect(
        FocusManager.instance.primaryFocus,
        same(containerOf(tester).read(titleSearchFocusProvider)),
        reason: 'the focused node is the title-bar search node',
      );
    });

    testWidgets('Esc closes the pane even with the Queue button focused', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      final Finder queueButton = find.descendant(
        of: find.byType(PlayerBar),
        matching: find.byIcon(AzuroseIcons.queueMusic),
      );
      await tester.tap(queueButton);
      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsOneWidget);

      // The button has focus now; Esc must still close the pane (review I5).
      await _pressKey(tester, LogicalKeyboardKey.escape);
      expect(find.byType(SupportingPane), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);
    });

    testWidgets('Esc exits the full-player route (pop and fallback)', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      final router = containerOf(tester).read(routerProvider);

      // Pushed player: Esc pops back to where the user was.
      router.push(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsOneWidget);

      await _pressKey(tester, LogicalKeyboardKey.escape);
      expect(find.byType(FullPlayerPage), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);

      // `go` player (nothing to pop): Esc falls back to Library (review I5).
      router.go(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      expect(find.byType(FullPlayerPage), findsOneWidget);

      await _pressKey(tester, LogicalKeyboardKey.escape);
      expect(find.byType(FullPlayerPage), findsNothing);
      expect(find.byType(LibraryPage), findsOneWidget);
    });

    testWidgets('the overlay pane leaves title bar and player bar usable', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(880, 800),
        snapshot: _playing(),
      );

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(find.byType(SupportingPane), findsOneWidget);

      // Title-bar window button stays hit-testable above the scrim (I6): a
      // tap there must not close the pane via the scrim.
      await tester.tap(_inTitleBar(find.byIcon(AzuroseIcons.minimize)));
      await tester.pumpAndSettle();
      expect(
        find.byType(SupportingPane),
        findsOneWidget,
        reason: 'title bar is not covered by the overlay',
      );

      // Player-bar transport stays usable too.
      await tester.tap(
        find.descendant(
          of: find.byType(PlayerBar),
          matching: find.byIcon(AzuroseIcons.pause),
        ),
      );
      await tester.pumpAndSettle();
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'togglePlayPause'),
        hasLength(1),
      );
      expect(find.byType(SupportingPane), findsOneWidget);

      // Tapping the scrim itself (content area) still closes the pane.
      await tester.tapAt(const Offset(300, 400));
      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsNothing);
    });
  });

  group('restored from backup (UX_SPEC §8.4)', () {
    testWidgets('shows the one-time dialog and Rescan rescans', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(restoredFromBackup: true),
      );

      expect(find.byType(AlertDialog), findsOneWidget);
      expect(find.text('Library restored from a backup'), findsOneWidget);
      expect(
        find.textContaining('Your library file was damaged'),
        findsOneWidget,
      );

      await tester.tap(find.text('Rescan'));
      await tester.pumpAndSettle();

      expect(find.byType(AlertDialog), findsNothing);
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'rescanLibrary'),
        hasLength(1),
      );
    });

    testWidgets('Dismiss closes it and it does not come back this session', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(restoredFromBackup: true),
      );
      expect(find.byType(AlertDialog), findsOneWidget);

      await tester.tap(find.text('Dismiss'));
      await tester.pumpAndSettle();
      expect(find.byType(AlertDialog), findsNothing);
      expect(
        bridge.calls.where((BridgeCall call) => call.name == 'rescanLibrary'),
        isEmpty,
      );

      // A later rebuild (another snapshot) must not re-show it.
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          libraryMeta: LibraryMeta(
            generation: 2,
            albumCount: 0,
            trackCount: 0,
            restoredFromBackup: true,
            folderCount: 1,
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byType(AlertDialog), findsNothing);
    });

    testWidgets('no dialog without a restore', (WidgetTester tester) async {
      await pumpApp(tester, size: const Size(1000, 800));
      expect(find.byType(AlertDialog), findsNothing);
    });

    testWidgets('dismissing, visiting the full player and coming back does not '
        're-show it', (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: testSnapshot(restoredFromBackup: true),
      );
      expect(find.byType(AlertDialog), findsOneWidget);

      await tester.tap(find.text('Dismiss'));
      await tester.pumpAndSettle();
      expect(find.byType(AlertDialog), findsNothing);

      // /player lives outside the ShellRoute: the shell unmounts here,
      // so a State-local flag would re-arm (WP5.13 review).
      containerOf(tester).read(routerProvider).go(PlayerRoutes.fullPlayer);
      await tester.pumpAndSettle();
      expect(find.byType(AlertDialog), findsNothing);

      containerOf(tester).read(routerProvider).go('/library');
      await tester.pumpAndSettle();
      expect(
        find.byType(AlertDialog),
        findsNothing,
        reason: 'coming back from the full player must not re-show it',
      );
      expect(
        bridge.calls.where((BridgeCall c) => c.name == 'rescanLibrary'),
        isEmpty,
      );
    });
  });
}
