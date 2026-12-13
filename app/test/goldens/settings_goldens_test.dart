/// Settings goldens (WP5.5): the wide list-detail at the primary desktop size and the
/// compact index / group pages. Fake settings are the defaults; the equalizer draws the
/// fake bridge's deterministic curve.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/app/router.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart' show fakePresetProfile;
import '../support/golden_harness.dart';
import '../support/pump_app.dart' show containerOf;

Future<void> _goTo(WidgetTester tester, String path) async {
  containerOf(tester).read(routerProvider).go(path);
  await tester.pumpAndSettle();
}

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('settings index wide 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );
    await _goTo(tester, '/settings');
    await app.expectGolden(tester, 'settings/settings_index_wide.png');
  });

  testWidgets('settings equalizer wide 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: goldenPlayingSnapshot(),
      albums: goldenAlbums,
    );
    // A shaped curve, so the golden proves the painter draws more than the flat line.
    app.bridge.peqCurrent = fakePresetProfile;
    await _goTo(tester, '/settings/equalizer');
    await app.expectGolden(tester, 'settings/settings_equalizer_wide.png');
  });

  testWidgets('settings index compact 400x800', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
    );
    await _goTo(tester, '/settings');
    await app.expectGolden(tester, 'settings/settings_index_compact.png');
  });

  testWidgets('settings about compact 400x800', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: goldenLibrarySnapshot(),
      albums: goldenAlbums,
    );
    await _goTo(tester, '/settings/about');
    await app.expectGolden(tester, 'settings/settings_about_compact.png');
  });
}
