/// Vietnamese goldens (WP5.17, D-24(10)): three wide screens that carry the
/// longest UI strings, so a translation that overflows a card, a settings row or
/// the full player fails here instead of on the owner's display. The app runs
/// with `ui.locale = "vi"` (GAP-U1), exactly as Settings → Appearance sets it.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'dart:convert';

import 'package:azurose/app/router.dart';
import 'package:azurose/features/library/library.dart';
import 'package:azurose/features/player/application/full_player_controller.dart';
import 'package:azurose/features/settings/application/settings_catalog_controller.dart';
import 'package:azurose/features/settings/settings.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/golden_harness.dart';
import '../support/pump_app.dart';

/// The UI-state entry Settings writes for Tiếng Việt.
final Map<String, String> _vietnamese = <String, String>{
  'ui.locale': jsonEncode('vi'),
};

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('library albums 1920x1080 in Vietnamese', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      uiState: _vietnamese,
    );
    containerOf(tester).read(routerProvider).go(LibraryRoutes.library);
    await tester.pumpAndSettle();
    // Guard: the golden would silently keep English if the locale never applied.
    expect(find.text('Danh sách phát'), findsWidgets);

    await app.expectGolden(tester, 'vi/library_albums_wide.png');
  });

  testWidgets('settings appearance 1920x1080 in Vietnamese', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
      uiState: _vietnamese,
    );
    containerOf(tester)
        .read(routerProvider)
        .go(SettingsRoutes.group(SettingsGroupId.appearance.slug));
    await tester.pumpAndSettle();
    expect(find.text('Ngôn ngữ'), findsOneWidget);

    await app.expectGolden(tester, 'vi/settings_appearance_wide.png');
  });

  testWidgets('full player 1920x1080 in Vietnamese', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
      albumTracks: goldenAlbumTracks,
      uiState: _vietnamese,
    );
    containerOf(tester).read(fullPlayerProvider.notifier).openLayer();
    await tester.pumpAndSettle();
    expect(find.text('Đang phát'), findsWidgets);

    await app.expectGolden(tester, 'vi/full_player_wide.png');
  });
}
