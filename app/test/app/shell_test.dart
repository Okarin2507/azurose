/// Shell tests (WP5.1, WP5.19a): the borderless title bar and its window
/// channel, the supporting-pane host (inline, overlay, Q/L/Esc), and the
/// fixed compact desktop rail (no toggle, no Search item).
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/app_shell.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/app/shell/supporting_pane.dart';
import 'package:azurose/app/shell/supporting_pane_controller.dart';
import 'package:azurose/app/shell/title_bar.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/library/presentation/sections/album_grid_section.dart';
import 'package:azurose/features/library/presentation/sections/artist_list_section.dart';
import 'package:azurose/features/library/presentation/sections/tracks_section.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:azurose_ui/widgets/azurose_logo.dart';
import 'package:azurose_ui/widgets/sliding_pill_bar.dart';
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

Finder _inTopBar(Finder matching) =>
    find.descendant(of: find.byType(DesktopTopNav), matching: matching);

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
      expect(_inTitleBar(find.byIcon(AzuroseIcons.cropSquare)), findsOneWidget);
      expect(_inTitleBar(find.byIcon(AzuroseIcons.close)), findsOneWidget);
    });

    testWidgets('wide windows carry the title-bar search field', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      expect(_inTopBar(find.byType(SearchBar)), findsOneWidget);
      // D-33: the legacy horizontal top bar carries the branded button.
      expect(_inTopBar(find.byType(AzuroseLogo)), findsOneWidget);
      expect(_inTopBar(find.text('Azurose')), findsOneWidget);
      expect(find.byType(NavigationRail), findsNothing);
    });

    testWidgets('tapping the title search field opens Search', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      await tester.tap(_inTopBar(find.byType(SearchBar)));
      await tester.pumpAndSettle();

      expect(find.byType(SearchPage), findsOneWidget);
      // D-33: the desktop top bar replaces the rail; the search pill carries
      // the active state.
      expect(find.byType(NavigationRail), findsNothing);
      final SearchBar pill = tester.widget(_inTopBar(find.byType(SearchBar)));
      expect(pill.backgroundColor, isNotNull);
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
      expect(_inTopBar(find.byIcon(AzuroseIcons.filterNone)), findsOneWidget);
      expect(_inTopBar(find.byIcon(AzuroseIcons.cropSquare)), findsNothing);

      await tester.tap(_inTopBar(find.byIcon(AzuroseIcons.minimize)));
      await tester.pumpAndSettle();
      await tester.tap(_inTopBar(find.byIcon(AzuroseIcons.filterNone)));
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
      expect(_inTopBar(find.byIcon(AzuroseIcons.cropSquare)), findsOneWidget);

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

      expect(_inTopBar(find.byIcon(AzuroseIcons.filterNone)), findsOneWidget);
      expect(_inTopBar(find.byIcon(AzuroseIcons.cropSquare)), findsNothing);
    });

    for (final double width in <double>[600, 800, 1024, 1280, 1440, 1920]) {
      testWidgets('the horizontal top bar fits ${width.toInt()} dp', (
        WidgetTester tester,
      ) async {
        await pumpApp(tester, size: Size(width, 800), snapshot: _playing());
        expect(tester.takeException(), isNull);
        expect(find.byType(DesktopTopNav), findsOneWidget);
        expect(tester.getSize(find.byType(DesktopTopNav)).height, 64);
        expect(find.byType(NavigationRail), findsNothing);
        expect(find.byType(NavigationBar), findsNothing);
      });
    }

    testWidgets('the top bar fits with YT Music enabled at 600 and 1440 dp', (
      WidgetTester tester,
    ) async {
      for (final double width in <double>[600, 1440]) {
        await pumpApp(
          tester,
          size: Size(width, 800),
          snapshot: testSnapshot(
            current: testTrack,
            playing: true,
            durationS: 240,
            ytmCompiled: true,
          ),
          settings: AppSettings.defaults().copyWith(ytmEnabled: true),
        );
        expect(tester.takeException(), isNull, reason: '$width dp');
        expect(
          _inTopBar(find.text('YT Music')),
          findsOneWidget,
          reason: '$width dp shows the YT Music pill',
        );
      }
    });

    testWidgets('the top-bar Add music menu scans picked folders and files', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _playing(),
      );
      bridge.pickedFolders = const <String>['/music'];
      await tester.tap(_inTopBar(find.text('Add music')));
      await tester.pumpAndSettle();
      expect(find.text('Add folders…'), findsOneWidget);
      expect(find.text('Add files…'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(MenuItemButton),
          matching: find.text('Rescan library'),
        ),
        findsOneWidget,
      );

      await tester.tap(find.text('Add folders…'));
      await tester.pumpAndSettle();
      expect(
        bridge.calls.any((BridgeCall call) => call.name == 'pickMusicFolders'),
        isTrue,
      );
      final BridgeCall scan = bridge.calls.singleWhere(
        (BridgeCall call) => call.name == 'scanFolders',
      );
      expect(scan.argument, const <String>['/music']);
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

    testWidgets('the pane is inline from 840 dp without the left rail', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(900, 800), snapshot: _playing());

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(find.byType(SupportingPane), findsOneWidget);
      final Rect pane = tester.getRect(find.byType(SupportingPane));
      expect(pane.width, supportingPaneWidth);
      expect(pane.right, 900);
      expect(
        tester.getSize(find.byType(LibraryPage)).width,
        900 - supportingPaneWidth,
        reason: '900-360 = 540 dp leaves at least 480 dp of content',
      );

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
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

  group('desktop horizontal top bar (D-33)', () {
    testWidgets('the legacy top bar replaces the rail at Large', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());

      expect(find.byType(NavigationRail), findsNothing);
      expect(find.byType(DesktopTopNav), findsOneWidget);
      expect(tester.getSize(find.byType(DesktopTopNav)).height, 64);
      for (final String label in <String>[
        'Albums',
        'Tracks',
        'Artists',
        'Playlists',
        'Stats',
      ]) {
        expect(_inTopBar(find.text(label)), findsOneWidget, reason: label);
      }
      expect(_inTopBar(find.byIcon(AzuroseIcons.menu)), findsNothing);

      // Opening the supporting pane leaves the top bar untouched.
      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(_inTopBar(find.text('Albums')), findsOneWidget);
      expect(find.byType(DesktopTopNav), findsOneWidget);

      await _pressKey(tester, LogicalKeyboardKey.escape);
      expect(find.byType(DesktopTopNav), findsOneWidget);
    });

    testWidgets('the brand button opens the keyboard shortcuts sheet', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());

      await tester.tap(_inTopBar(find.text('Azurose')));
      await tester.pumpAndSettle();
      expect(find.byType(Dialog), findsOneWidget);
      expect(find.text('Keyboard shortcuts'), findsWidgets);
    });

    testWidgets('tapping Albums/Tracks/Artists switches the library tab', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: _playing(),
        artists: const <ArtistSummary>[
          ArtistSummary(
            key: 'artist',
            name: 'Artist',
            albumCount: 1,
            trackCount: 1,
            newestAddedAt: 0,
          ),
        ],
      );

      bool pillActive(String label) {
        final SlidingPillBar bar = tester.widget(
          _inTopBar(find.byType(SlidingPillBar)),
        );
        return bar.activeIndex ==
            bar.items.indexWhere((SlidingPillItem item) => item.label == label);
      }

      expect(pillActive('Albums'), isTrue);
      expect(pillActive('Tracks'), isFalse);
      expect(pillActive('Artists'), isFalse);

      await tester.tap(_inTopBar(find.text('Artists')));
      await tester.pumpAndSettle();
      expect(find.byType(ArtistListSection), findsOneWidget);
      expect(find.byType(GridView), findsOneWidget);
      expect(pillActive('Artists'), isTrue);
      expect(pillActive('Albums'), isFalse);

      await tester.tap(_inTopBar(find.text('Tracks')));
      await tester.pumpAndSettle();
      expect(find.byType(TracksSection), findsOneWidget);
      expect(pillActive('Tracks'), isTrue);
      expect(pillActive('Artists'), isFalse);

      await tester.tap(_inTopBar(find.text('Albums')));
      await tester.pumpAndSettle();
      expect(find.byType(AlbumGridSection), findsOneWidget);
      expect(pillActive('Albums'), isTrue);
      expect(pillActive('Tracks'), isFalse);
    });

    testWidgets('the sliding pill clears on Settings and Search routes', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1440, 900), snapshot: _playing());
      SlidingPillBar bar() =>
          tester.widget(_inTopBar(find.byType(SlidingPillBar)));

      expect(bar().activeIndex, 0);

      containerOf(tester).read(routerProvider).go('/stats');
      await tester.pumpAndSettle();
      expect(bar().activeIndex, 4);

      containerOf(tester).read(routerProvider).go('/settings');
      await tester.pumpAndSettle();
      expect(bar().activeIndex, isNull);
      expect(
        find.descendant(
          of: find.byType(SlidingPillBar),
          matching: find.byKey(SlidingPillBar.pillKey),
        ),
        findsNothing,
      );

      containerOf(tester).read(routerProvider).go('/search');
      await tester.pumpAndSettle();
      expect(bar().activeIndex, isNull);
    });
  });

  group('spring pane and layer transitions (WP-DESK-1)', () {
    AppSnapshot reducedMotion() => testSnapshot(
      current: testTrack,
      playing: true,
      durationS: 240,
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
    );

    Future<void> sendKey(WidgetTester tester, LogicalKeyboardKey key) async {
      await tester.sendKeyDownEvent(key);
      await tester.sendKeyUpEvent(key);
    }

    testWidgets('the inline pane springs open and unmounts once closed', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());
      expect(tester.getSize(find.byType(LibraryPage)).width, 1000);

      await sendKey(tester, LogicalKeyboardKey.keyQ);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(find.byType(SupportingPane), findsOneWidget);
      final double midOpen = tester.getSize(find.byType(LibraryPage)).width;
      expect(midOpen, greaterThan(640));
      expect(midOpen, lessThan(1000));

      await tester.pumpAndSettle();
      expect(tester.getSize(find.byType(LibraryPage)).width, 640);
      expect(
        tester.getSize(find.byType(SupportingPane)).width,
        supportingPaneWidth,
      );

      await sendKey(tester, LogicalKeyboardKey.keyQ);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(
        find.byType(SupportingPane),
        findsOneWidget,
        reason: 'the pane stays mounted while its closing spring runs',
      );
      final double midClose = tester.getSize(find.byType(LibraryPage)).width;
      expect(midClose, greaterThan(640));
      expect(midClose, lessThan(1000));

      await tester.pumpAndSettle();
      expect(find.byType(SupportingPane), findsNothing);
      expect(tester.getSize(find.byType(LibraryPage)).width, 1000);
    });

    testWidgets('disableAnimations snaps the pane open and closed', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        snapshot: reducedMotion(),
      );
      expect(
        MediaQuery.disableAnimationsOf(tester.element(find.byType(AppShell))),
        isTrue,
      );

      await sendKey(tester, LogicalKeyboardKey.keyQ);
      await tester.pump();
      expect(find.byType(SupportingPane), findsOneWidget);
      expect(tester.getSize(find.byType(LibraryPage)).width, 640);

      await sendKey(tester, LogicalKeyboardKey.keyQ);
      await tester.pump();
      expect(find.byType(SupportingPane), findsNothing);
      expect(tester.getSize(find.byType(LibraryPage)).width, 1000);
    });

    testWidgets(
      'the wide layer fades/scales in and out over an excluded page',
      (WidgetTester tester) async {
        await pumpApp(
          tester,
          size: const Size(1440, 900),
          snapshot: _playing(),
        );
        await sendKey(tester, LogicalKeyboardKey.keyF);
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 60));
        expect(find.byType(FullPlayerLayer), findsOneWidget);
        expect(find.byType(PlayerBar), findsNothing);
        expect(
          tester
              .widgetList<TickerMode>(
                find.ancestor(
                  of: find.byType(LibraryPage),
                  matching: find.byType(TickerMode),
                ),
              )
              .any((TickerMode mode) => !mode.enabled),
          isTrue,
        );
        expect(
          tester
              .widgetList<ExcludeSemantics>(
                find.ancestor(
                  of: find.byType(LibraryPage),
                  matching: find.byType(ExcludeSemantics),
                ),
              )
              .any((ExcludeSemantics widget) => widget.excluding),
          isTrue,
        );
        expect(
          tester
              .widgetList<ExcludeFocus>(
                find.ancestor(
                  of: find.byType(LibraryPage),
                  matching: find.byType(ExcludeFocus),
                ),
              )
              .any((ExcludeFocus widget) => widget.excluding),
          isTrue,
        );

        await tester.pumpAndSettle();
        expect(find.byType(FullPlayerLayer), findsOneWidget);

        await sendKey(tester, LogicalKeyboardKey.escape);
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 60));
        expect(
          find.byType(FullPlayerLayer),
          findsOneWidget,
          reason: 'the layer stays mounted while its closing spring runs',
        );
        await tester.pumpAndSettle();
        expect(find.byType(FullPlayerLayer), findsNothing);
        expect(find.byType(PlayerBar), findsOneWidget);
      },
    );

    testWidgets('disableAnimations snaps the wide layer open and closed', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1440, 900),
        snapshot: reducedMotion(),
      );
      await sendKey(tester, LogicalKeyboardKey.keyF);
      await tester.pump();
      expect(find.byType(FullPlayerLayer), findsOneWidget);
      await sendKey(tester, LogicalKeyboardKey.escape);
      await tester.pump();
      expect(find.byType(FullPlayerLayer), findsNothing);
    });
  });

  group('review fixes (WP5.1 I4/I5/I6)', () {
    testWidgets('typing in the title bar keeps focus there (wide)', (
      WidgetTester tester,
    ) async {
      await pumpApp(tester, size: const Size(1000, 800), snapshot: _playing());

      final Finder titleSearch = _inTopBar(find.byType(SearchBar));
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

    testWidgets('the inline pane leaves top bar and player bar usable', (
      WidgetTester tester,
    ) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(880, 800),
        snapshot: _playing(),
      );

      await _pressKey(tester, LogicalKeyboardKey.keyQ);
      expect(find.byType(SupportingPane), findsOneWidget);

      // The top bar window button stays hit-testable beside the inline pane.
      await tester.tap(_inTopBar(find.byIcon(AzuroseIcons.minimize)));
      await tester.pumpAndSettle();
      expect(
        find.byType(SupportingPane),
        findsOneWidget,
        reason: 'the top bar is never covered by the pane',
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

      await _pressKey(tester, LogicalKeyboardKey.escape);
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
