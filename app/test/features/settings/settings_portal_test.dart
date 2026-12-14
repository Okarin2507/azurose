/// Portal pickers in Settings (WP5.8): the library Add folders/files rows use the native
/// picker when one exists and fall back to the typed-path dialog when it does not; the
/// controller turns the bridge's picker-unavailable error into [PickerUnavailable].
library;

import 'dart:ui' show Size;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:azurose/features/settings/presentation/widgets/settings_text_entry_dialog.dart';
import 'package:material_ui/material_ui.dart' show FilledButton, TextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

const rust_engine.BridgeError _unavailable = rust_engine.BridgeError(
  code: rust_engine.BridgeErrorCode.folderPickerUnavailable,
  message: 'no FileChooser portal',
);

Future<SettingsController> _controller(WidgetTester tester) async {
  final SettingsController controller = containerOf(tester)
      .read(settingsControllerProvider.notifier);
  // Build once so the notifier has loaded settings (as the page would).
  await containerOf(tester).read(settingsControllerProvider.future);
  return controller;
}

void main() {
  testWidgets('Add folders uses the portal picker and scans the picks', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    bridge.pickedFolders = const <String>['/music/picked'];

    containerOf(tester).read(routerProvider).go('/settings/library');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add folders…'));
    await tester.pumpAndSettle();

    final BridgeCall picker = bridge.calls.singleWhere(
      (BridgeCall call) => call.name == 'pickMusicFolders',
    );
    expect(picker, isNotNull);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'scanFolders'),
      hasLength(1),
    );
    expect(
      bridge.calls
          .singleWhere((BridgeCall call) => call.name == 'scanFolders')
          .argument,
      <String>['/music/picked'],
    );
  });

  testWidgets('without a picker, Add folders falls back to typing the path', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    bridge.pickFoldersError = _unavailable;

    containerOf(tester).read(routerProvider).go('/settings/library');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add folders…'));
    await tester.pumpAndSettle();

    final Finder dialogField = find.descendant(
      of: find.byType(SettingsTextEntryDialog),
      matching: find.byType(TextField),
    );
    expect(dialogField, findsOneWidget);
    await tester.enterText(dialogField, '/music/typed');
    await tester.pump();
    await tester.tap(
      find.descendant(
        of: find.byType(SettingsTextEntryDialog),
        matching: find.byType(FilledButton),
      ),
    );
    await tester.pumpAndSettle();

    expect(
      bridge.calls
          .singleWhere((BridgeCall call) => call.name == 'scanFolders')
          .argument,
      <String>['/music/typed'],
      reason: 'calls: ${bridge.calls}',
    );
  });

  testWidgets('an internal picker failure shows the failure snackbar', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    bridge.pickFoldersError = const rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.internal,
      message: 'portal exploded',
    );

    containerOf(tester).read(routerProvider).go('/settings/library');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add folders…'));
    await tester.pumpAndSettle();

    expect(find.text('Couldn\'t open the file picker.'), findsOneWidget);
    expect(find.byType(SettingsTextEntryDialog), findsNothing);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'scanFolders'),
      isEmpty,
    );
  });

  testWidgets('a cancelled picker does nothing', (WidgetTester tester) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    bridge.pickedFolders = const <String>[];

    containerOf(tester).read(routerProvider).go('/settings/library');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Add folders…'));
    await tester.pumpAndSettle();

    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'scanFolders'),
      isEmpty,
    );
    expect(find.byType(SettingsTextEntryDialog), findsNothing);
  });

  testWidgets('controller pickers map cancelled and unavailable distinctly', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    final SettingsController controller = await _controller(tester);

    bridge.pickedFiles = const <String>['/music/a.flac'];
    bridge.pickedImportFile = '/music/list.m3u8';
    bridge.pickedExportFile = '/out/azurose-backup.zip';
    bridge.pickedHistoryFiles = const <String>['/hist.jsonl'];

    expect(await controller.pickMusicFiles(), <String>['/music/a.flac']);
    expect(await controller.pickPlaylistImportFile(), '/music/list.m3u8');
    expect(await controller.pickBackupExportFile(), '/out/azurose-backup.zip');
    expect(await controller.pickListenHistoryFiles(), <String>['/hist.jsonl']);
    expect(await controller.pickPeqImportFile(), '/music/list.m3u8');
    expect(
      await controller.pickPeqExportFile('Flat'),
      '/out/azurose-backup.zip',
    );
    expect(
      bridge.calls
          .singleWhere((BridgeCall call) => call.name == 'pickPeqExportFile')
          .argument,
      'Flat.txt',
      reason: 'the portal appends .txt itself; suggesting .apo made .apo.txt',
    );

    bridge.pickersError = _unavailable;
    await expectLater(
      controller.pickMusicFiles(),
      throwsA(isA<PickerUnavailable>()),
    );
    await expectLater(
      controller.pickPlaylistImportFile(),
      throwsA(isA<PickerUnavailable>()),
    );
    await expectLater(
      controller.pickBackupExportFile(),
      throwsA(isA<PickerUnavailable>()),
    );
    await expectLater(
      controller.pickListenExportFile(csv: true),
      throwsA(isA<PickerUnavailable>()),
    );
    await expectLater(
      controller.pickPeqExportFile('Flat'),
      throwsA(isA<PickerUnavailable>()),
    );
  });
}
