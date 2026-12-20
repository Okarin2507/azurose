/// Album routes: an opaque key is percent-encoded once on the way in and decoded once by
/// go_router, so `%`, `/`, `#`, `?`, spaces, U+001F and non-ASCII names all survive (I9).
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/playlists/playlists.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

/// Keys that break under a second `Uri.decodeComponent` or a missing encode.
const List<String> _keys = <String>[
  '狂言\u001F米津玄師',
  'Đen Vâu\u001FĐen Vâu',
  '100% Pure\u001FArtist',
  'Sale 50%25\u001FArtist',
  'A%2FB\u001FArtist',
  'A/B\u001FArtist',
  'Hash#Tag?\u001FArtist',
  'Space Name\u001FArtist',
  'Control\u001FCharacter',
];

void main() {
  testWidgets('a direct album location keeps every reserved character', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));

    for (final String key in _keys) {
      containerOf(tester).read(routerProvider).go(LibraryRoutes.album(key));
      await tester.pumpAndSettle();

      expect(
        tester.widget<AlbumDetailPage>(find.byType(AlbumDetailPage)).albumKey,
        key,
        reason: 'key $key survives the route',
      );
    }
  });

  for (final String key in _keys) {
    testWidgets('the card route keeps ${key.replaceAll('\u001F', ' / ')}', (
      WidgetTester tester,
    ) async {
      await pumpApp(
        tester,
        size: const Size(1000, 800),
        albums: <AlbumSummary>[
          AlbumSummary(
            key: key,
            name: key.split('\u001F').first,
            artist: key.split('\u001F').last,
            year: 2020,
            trackCount: 1,
            durationS: 60,
          ),
        ],
      );

      await tester.tap(find.text(key.split('\u001F').first).first);
      await tester.pumpAndSettle();

      expect(
        tester.widget<AlbumDetailPage>(find.byType(AlbumDetailPage)).albumKey,
        key,
        reason: 'the grid encodes the key exactly once',
      );
    });
  }

  testWidgets('top-level shell routes fade and rise without stalling rapid tabs', (
    WidgetTester tester,
  ) async {
    await pumpApp(tester, size: const Size(1000, 800));
    final router = containerOf(tester).read(routerProvider);

    router.go(PlaylistsRoutes.playlists);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));
    expect(find.byType(PlaylistsPage), findsOneWidget);
    final Iterable<FadeTransition> fades = tester
        .widgetList<FadeTransition>(
          find.ancestor(
            of: find.byType(PlaylistsPage),
            matching: find.byType(FadeTransition),
          ),
        );
    expect(
      fades.any(
        (FadeTransition fade) =>
            fade.opacity.value > 0.0 && fade.opacity.value < 1.0,
      ),
      isTrue,
      reason: 'the incoming page fades in over the 200 ms transition',
    );

    // Rapid tab clicks during the transition must settle on the last route.
    router.go('/stats');
    await tester.pump(const Duration(milliseconds: 30));
    router.go(PlaylistsRoutes.playlists);
    await tester.pump(const Duration(milliseconds: 30));
    router.go(LibraryRoutes.library);
    await tester.pump(const Duration(milliseconds: 30));
    await tester.pumpAndSettle();

    expect(find.byType(LibraryPage), findsOneWidget);
    expect(find.byType(PlaylistsPage), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('disableAnimations makes shell route switches instant', (
    WidgetTester tester,
  ) async {
    await pumpApp(
      tester,
      size: const Size(1000, 800),
      snapshot: testSnapshot(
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
    expect(
      MediaQuery.disableAnimationsOf(tester.element(find.byType(LibraryPage))),
      isTrue,
    );
    final router = containerOf(tester).read(routerProvider);
    router.go(PlaylistsRoutes.playlists);
    await tester.pump();

    expect(find.byType(PlaylistsPage), findsOneWidget);
    expect(
      find.ancestor(
        of: find.byType(PlaylistsPage),
        matching: find.byType(FadeTransition),
      ),
      findsNothing,
    );
    expect(find.byType(LibraryPage), findsNothing);
    expect(tester.takeException(), isNull);
  });
}
