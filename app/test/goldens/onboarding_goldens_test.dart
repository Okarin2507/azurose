/// Onboarding and global-state goldens (WP5.13): the welcome screen at the
/// primary desktop size and on compact, the scanning empty library, and the
/// restored-from-backup dialog.
@TestOn('linux')
@Tags(<String>['golden'])
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/fake_bridge.dart';
import '../support/golden_harness.dart';

void main() {
  setUpAll(loadGoldenFonts);

  testWidgets('onboarding, wide, 1920x1080', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
    );

    await app.expectGolden(tester, 'onboarding/onboarding_wide.png');
  });

  testWidgets('onboarding, compact', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: compactSize,
      snapshot: testSnapshot(libraryFolderCount: 0, libraryTrackCount: 0),
    );

    await app.expectGolden(tester, 'onboarding/onboarding_compact.png');
  });

  testWidgets('empty library while scanning', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: testSnapshot(libraryGeneration: 1),
    );
    app.bridge.emit(
      const ProjectionEvent(
        seq: 2,
        scanProgress: ScanProgress(phase: 'scanning', scanned: 3, total: 10),
      ),
    );

    await app.expectGolden(tester, 'onboarding/library_empty_scanning.png');
  });

  testWidgets('restored-from-backup dialog', (WidgetTester tester) async {
    final GoldenApp app = await pumpGoldenApp(
      tester,
      size: desktopSize,
      snapshot: testSnapshot(libraryGeneration: 1, restoredFromBackup: true),
      albums: goldenAlbums,
    );

    await app.expectGolden(tester, 'onboarding/restored_dialog.png');
  });
}
