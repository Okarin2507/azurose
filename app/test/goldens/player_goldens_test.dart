/// Player-bar goldens (WP4.5): the desktop bar playing and paused at 1920×1080, and the compact
/// mini player.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:flutter_test/flutter_test.dart';

import '../support/golden_harness.dart';

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('player bar playing, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'player/player_bar_playing.png');
  });

  testWidgets('player bar paused, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenPausedSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'player/player_bar_paused.png');
  });

  testWidgets('mini player, compact playing', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'player/player_bar_compact_playing.png');
  });
}
