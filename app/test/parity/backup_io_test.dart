/// WP5.11 parity: backup ZIP and M3U import/export wiring (Appendix B
/// "M3U and backup ZIP import/export").
///
/// The dispatch lives in Settings → Backup and restore: a `.zip` is a full
/// backup merge, an `.m3u`/`.m3u8` adds one playlist (UX-D14), and export
/// writes a backup ZIP. The bridge commands had no widget test.
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

Future<FakeBridge> _openBackup(WidgetTester tester) async {
  final FakeBridge bridge = await pumpApp(tester, size: const Size(1920, 1080));
  containerOf(tester).read(routerProvider).go('/settings/backup');
  await tester.pumpAndSettle();
  return bridge;
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets('export writes the picked backup ZIP', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openBackup(tester);
    bridge.pickedExportFile = '/tmp/azurose-backup.zip';

    await tester.tap(find.widgetWithText(FilledButton, 'Export backup…'));
    await tester.pumpAndSettle();

    final List<BridgeCall> exported = _calls(bridge, 'exportBackupZip');
    expect(exported, hasLength(1));
    expect(exported.single.argument, '/tmp/azurose-backup.zip');
  });

  testWidgets('a .m3u8 import adds a playlist, not a backup', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await _openBackup(tester);
    bridge.pickedImportFile = '/music/list.m3u8';

    await tester.tap(
      find.widgetWithText(FilledButton, 'Import backup or playlist…'),
    );
    await tester.pumpAndSettle();

    final List<BridgeCall> imported = _calls(bridge, 'importPlaylistM3u');
    expect(imported, hasLength(1));
    expect(imported.single.argument, '/music/list.m3u8');
    expect(_calls(bridge, 'importBackupZip'), isEmpty);
  });

  testWidgets('a .zip import merges the backup', (WidgetTester tester) async {
    final FakeBridge bridge = await _openBackup(tester);
    bridge.pickedImportFile = '/tmp/azurose-backup.zip';

    await tester.tap(
      find.widgetWithText(FilledButton, 'Import backup or playlist…'),
    );
    await tester.pumpAndSettle();

    final List<BridgeCall> imported = _calls(bridge, 'importBackupZip');
    expect(imported, hasLength(1));
    expect(imported.single.argument, <String, Object>{
      'path': '/tmp/azurose-backup.zip',
      'replace': false,
    });
    expect(_calls(bridge, 'importPlaylistM3u'), isEmpty);
  });
}
