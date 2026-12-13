/// Shell goldens (WP4.5): the four window size classes with a populated library and a playing
/// track, so the navigation component and the player bar are visible together.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:flutter_test/flutter_test.dart';

import '../support/golden_harness.dart';

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('shell compact 400x800', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'shell/shell_compact.png');
  });

  testWidgets('shell medium 800x900', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: mediumSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'shell/shell_medium.png');
  });

  testWidgets('shell large 1440x900', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: largeSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'shell/shell_large.png');
  });

  testWidgets('shell wide 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'shell/shell_wide.png');
  });
}
