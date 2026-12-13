/// Player-bar goldens (WP4.5): the desktop bar playing and paused, shown on the album detail
/// page at 1440×900 so they are a distinct state from the shell goldens. The compact mini player
/// is covered by `shell/shell_compact.png`.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/features/library/library.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/golden_harness.dart';
import '../support/pump_app.dart';

Future<GoldenApp> _pumpBar(WidgetTester tester, {required bool playing}) async {
  final GoldenApp app = await pumpGoldenApp(
    tester,
    size: largeSize,
    snapshot: playing ? goldenPlayingSnapshot() : goldenPausedSnapshot(),
    albums: goldenAlbums,
    albumTracks: goldenAlbumTracks,
  );
  containerOf(tester)
      .read(routerProvider)
      .go(LibraryRoutes.album(goldenAlbums.first.key));
  await tester.pumpAndSettle();
  return app;
}

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('player bar playing, album detail 1440x900', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await _pumpBar(tester, playing: true);

    await app.expectGolden(tester, 'player/player_bar_playing.png');
  });

  testWidgets('player bar paused, album detail 1440x900', (
    WidgetTester tester,
  ) async {
    final GoldenApp app = await _pumpBar(tester, playing: false);

    await app.expectGolden(tester, 'player/player_bar_paused.png');
  });
}
