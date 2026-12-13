/// Widget tests for the shell, the router and the two P4 screens.
///
/// The fake bridge overrides `bridgeProvider`, so nothing here touches the FFI; the sizes match
/// UX_SPEC §2.2's classes exactly.
library;

import 'package:azurose/app/app.dart';
import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/player.dart';
import 'package:azurose/features/search/search.dart';
import 'package:azurose_ui/icons/azurose_icons.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';

const ThemeSetup _theme = ThemeSetup(
  seed: 0x6750A4,
  accentFromCover: false,
  colorScheme: ColorSchemePreference.light,
);

const Track _track = Track(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 240,
);

const AlbumSummary _album = AlbumSummary(
  key: 'Album\u001FArtist',
  name: 'Album',
  artist: 'Artist',
  year: 2020,
  trackCount: 2,
  durationS: 240,
);

Future<FakeBridge> pumpApp(
  WidgetTester tester, {
  required Size size,
  AppSnapshot? snapshot,
  List<AlbumSummary> albums = const <AlbumSummary>[],
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
  addTearDown(tester.view.reset);

  final FakeBridge bridge = FakeBridge(
    currentSnapshot: snapshot ?? testSnapshot(),
    albums: albums,
  );
  addTearDown(bridge.dispose);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
      child: const AzuroseApp(themeSetup: _theme),
    ),
  );
  await tester.pumpAndSettle();
  return bridge;
}

void main() {
  testWidgets('compact width uses the NavigationBar and the mini player', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(500, 800));

    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    expect(find.byType(LibraryPage), findsOneWidget);
    // The mini player is part of the shell at compact width.
    expect(find.byIcon(AzuroseIcons.playArrow), findsOneWidget);
  });

  testWidgets('expanded width uses the NavigationRail and the player bar', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.text('Nothing playing'), findsOneWidget);
  });

  testWidgets('the player bar spans the window below the rail and bar', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));
    final Rect bar = tester.getRect(find.byType(PlayerBar));
    final Rect rail = tester.getRect(find.byType(NavigationRail));
    expect(bar.left, 0);
    expect(bar.width, 1000, reason: 'the bar spans the whole window');
    expect(bar.bottom, 800);
    expect(rail.bottom, bar.top, reason: 'the bar sits below the rail');
    expect(rail.left, 0);

    await pumpApp(tester, size: const Size(500, 800));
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

  testWidgets('choosing Search navigates to its destination', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    await tester.tap(find.byIcon(AzuroseIcons.search));
    await tester.pumpAndSettle();

    expect(find.byType(SearchPage), findsOneWidget);
    expect(find.byType(LibraryPage), findsNothing);
  });

  testWidgets('an unknown location falls back to Library', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));
    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(AzuroseApp)),
    );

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

  testWidgets('an album card plays that album', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      albums: const <AlbumSummary>[_album],
    );

    await tester.tap(find.text('Album'));
    await tester.pumpAndSettle();

    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'playAlbum'),
      hasLength(1),
    );
    expect(bridge.calls.last.argument, _album.key);
  });

  testWidgets('the player bar shows the track and sends play/pause', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(current: _track, playing: true, durationS: 240),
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

  testWidgets('Space toggles playback from the shell', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1000, 800),
    );

    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    await tester.pumpAndSettle();

    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'togglePlayPause'),
      hasLength(1),
    );
  });

  testWidgets('Ctrl+F opens Search and focuses its field', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.byType(SearchPage), findsOneWidget);
    final FocusNode focus = FocusManager.instance.primaryFocus!;
    expect(focus.debugLabel, 'search');
  });
}
