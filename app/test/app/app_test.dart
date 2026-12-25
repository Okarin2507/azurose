/// Widget tests for the shell, the router and the two P4 screens.
///
/// The fake bridge overrides `bridgeProvider`, so nothing here touches the FFI; the sizes match
/// UX_SPEC §2.2's classes exactly.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/app/shell/desktop_top_nav.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

void main() {
  testWidgets('compact width uses the NavigationBar and the mini player', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(500, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );

    expect(find.byType(NavigationBar), findsOneWidget);
    // The compact bar holds Library, Playlists, Stats, Settings (Search is in
    // the compact Library header; YT Music joins when enabled).
    final NavigationBar bar = tester.widget(find.byType(NavigationBar));
    expect(bar.destinations, hasLength(4));
    expect(find.byType(NavigationRail), findsNothing);
    expect(find.byType(LibraryPage), findsOneWidget);
    // The mini player is part of the shell at compact width.
    expect(find.byIcon(AzuroseIcons.playArrow), findsOneWidget);
  });

  testWidgets('expanded width uses the horizontal top bar and player bar', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, durationS: 240),
    );

    expect(find.byType(DesktopTopNav), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.text('One'), findsOneWidget);
    expect(find.text('Artist'), findsOneWidget);
    // Top bar items must sit vertically centred in the 64 dp bar.
    final Rect topBarRect = tester.getRect(find.byType(DesktopTopNav));
    final Rect searchRect = tester.getRect(
      find.descendant(
        of: find.byType(DesktopTopNav),
        matching: find.byType(SearchBar),
      ),
    );
    expect(searchRect.center.dy, closeTo(topBarRect.center.dy, 1.0));
  });

  testWidgets('the player bar spans the window below the rail and bar', (
    WidgetTester tester,
  ) async {
    final AppSnapshot playing = testSnapshot(
      current: testTrack,
      durationS: 240,
    );
    await pumpApp(tester, size: const Size(1000, 800), snapshot: playing);
    final Rect bar = tester.getRect(find.byType(PlayerBar));
    final Rect topBar = tester.getRect(find.byType(DesktopTopNav));
    expect(bar.left, 0);
    expect(bar.width, 1000, reason: 'the bar spans the whole window');
    expect(bar.bottom, 800);
    expect(topBar.left, 0);
    expect(topBar.width, 1000);
    expect(topBar.bottom, lessThanOrEqualTo(bar.top));

    await pumpApp(tester, size: const Size(500, 800), snapshot: playing);
    final Rect mini = tester.getRect(find.byType(PlayerBar));
    final Rect navigation = tester.getRect(find.byType(NavigationBar));
    expect(mini.left, 0);
    expect(mini.width, 500);
    expect(
      mini.bottom,
      navigation.top,
      reason: 'the compact NavigationBar stays under the mini player',
    );
  });

  testWidgets('the player bar is not drawn when nothing is loaded', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    expect(find.text('Nothing playing'), findsNothing);
    expect(find.byType(Slider), findsNothing);
    expect(tester.getSize(find.byType(PlayerBar)).height, 0);
  });

  testWidgets('choosing Search navigates to its destination', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    // D-33: the horizontal top bar carries the Search pill; there is no
    // desktop rail and no Search item in the nav pills.
    expect(find.byType(NavigationRail), findsNothing);
    await tester.tap(
      find.descendant(
        of: find.byType(DesktopTopNav),
        matching: find.byType(SearchBar),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(SearchPage), findsOneWidget);
    expect(find.byType(LibraryPage), findsNothing);
    final SearchBar pill = tester.widget(
      find.descendant(
        of: find.byType(DesktopTopNav),
        matching: find.byType(SearchBar),
      ),
    );
    expect(pill.backgroundColor, isNotNull);
  });

  testWidgets('an unknown location falls back to Library', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));
    final ProviderContainer container = containerOf(tester);

    container.read(routerProvider).go('/no-such-route');
    await tester.pumpAndSettle();

    expect(find.byType(LibraryPage), findsOneWidget);
    expect(
      container
          .read(routerProvider)
          .routerDelegate
          .currentConfiguration
          .uri
          .path,
      LibraryRoutes.library,
    );
  });

  testWidgets('the player bar shows the track and sends play/pause', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: testTrack, playing: true, durationS: 240),
    );

    expect(find.text('One'), findsOneWidget);
    expect(find.text('Artist'), findsOneWidget);

    await tester.tap(find.byIcon(AzuroseIcons.pause));
    await tester.pumpAndSettle();

    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'togglePlayPause'),
      hasLength(1),
    );
  });

  testWidgets('an empty library shows the state message and its action', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    expect(find.text('Library is empty'), findsOneWidget);
    expect(find.text('Add music'), findsOneWidget);
  });

  testWidgets('the lifecycle observer sends a playback tick mode', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'setTickMode'),
      isNotEmpty,
    );
  });
}
