/// "Add music" (WP5.13 review): the re-entry guard and the failure
/// surfacing that replaced the silent debugPrint.
library;

import 'dart:async';

import 'package:azurose/core/actions/snackbar_service.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/src/rust/api/engine.dart' as rust_engine;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../../support/fake_bridge.dart';

void main() {
  late FakeBridge bridge;
  late ProviderContainer container;
  late LibraryPlaybackController controller;

  setUp(() {
    bridge = FakeBridge(currentSnapshot: testSnapshot());
    container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    controller = container.read(libraryPlaybackProvider);
  });

  test('a second pick while one is in flight is refused (busy)', () async {
    bridge.pickGate = Completer<List<String>>();

    final Future<AddMusicOutcome> first = controller.pickAndScanMusicFolders(
      failureText: 'failed',
      unavailableText: 'unavailable',
    );
    // The picker is "open": a second click must not open another one.
    expect(
      await controller.pickAndScanMusicFolders(
        failureText: 'failed',
        unavailableText: 'unavailable',
      ),
      AddMusicOutcome.busy,
    );
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'pickMusicFolders'),
      hasLength(1),
    );

    bridge.pickGate!.complete(<String>['/music']);
    expect(await first, AddMusicOutcome.started);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
      hasLength(1),
    );
  });

  test('a picker failure surfaces as an error snackbar', () async {
    bridge.pickFoldersError = StateError('portal exploded');

    final AddMusicOutcome outcome = await controller.pickAndScanMusicFolders(
      failureText: 'Could not open the picker.',
      unavailableText: 'unavailable',
    );
    expect(outcome, AddMusicOutcome.failed);

    final SnackMessage? shown = container
        .read(actionSnackBarProvider)
        .current
        .value;
    expect(shown, isNotNull);
    expect(shown!.text, 'Could not open the picker.');
    expect(shown.isError, isTrue);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
      isEmpty,
    );
  });

  test('no system picker surfaces the unavailable sentence', () async {
    bridge.pickFoldersError = const rust_engine.BridgeError(
      code: rust_engine.BridgeErrorCode.folderPickerUnavailable,
      message: 'the FileChooser portal is not available',
    );

    final AddMusicOutcome outcome = await controller.pickAndScanMusicFolders(
      failureText: 'Could not open the picker.',
      unavailableText: 'The system folder picker isn\'t available here.',
    );
    expect(outcome, AddMusicOutcome.unavailable);
    expect(
      container.read(actionSnackBarProvider).current.value?.text,
      'The system folder picker isn\'t available here.',
    );
  });

  test('cancelling the picker scans nothing and shows nothing', () async {
    bridge.pickedFolders = const <String>[];

    expect(
      await controller.pickAndScanMusicFolders(
        failureText: 'x',
        unavailableText: 'y',
      ),
      AddMusicOutcome.cancelled,
    );
    expect(container.read(actionSnackBarProvider).current.value, isNull);
    expect(
      bridge.calls.where((BridgeCall c) => c.name == 'scanFolders'),
      isEmpty,
    );
  });

  test('the guard releases after a failure', () async {
    bridge.pickFoldersError = StateError('boom');
    expect(
      await controller.pickAndScanMusicFolders(
        failureText: 'x',
        unavailableText: 'y',
      ),
      AddMusicOutcome.failed,
    );

    bridge.pickFoldersError = null;
    bridge.pickedFolders = <String>['/music'];
    expect(
      await controller.pickAndScanMusicFolders(
        failureText: 'x',
        unavailableText: 'y',
      ),
      AddMusicOutcome.started,
    );
  });
}
