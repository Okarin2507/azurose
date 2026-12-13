/// WP5.16d Dart surface: coded notices (GAP-E6), coded not-bit-perfect reasons (GAP-E8),
/// output-device-lost (GAP-E9), `inspectBackupZip` (GAP-B5) and UI state (GAP-U1) — all
/// through the fake bridge and the projection store, no FFI.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 200; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(Duration.zero);
  }
  fail('timed out waiting for $what');
}

void main() {
  group('FakeBridge UI state (GAP-U1)', () {
    test('stores, reads sorted, and deletes ui. keys', () async {
      final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
      addTearDown(bridge.dispose);

      await bridge.setUiState(<String, String?>{
        'ui.locale': '"vi"',
        'ui.recentSearches': '["a","b"]',
        'ui.window.size': '{"w":800}',
      });
      expect(await bridge.uiState(), <String, String>{
        'ui.locale': '"vi"',
        'ui.recentSearches': '["a","b"]',
        'ui.window.size': '{"w":800}',
      });

      await bridge.setUiState(<String, String?>{'ui.locale': null});
      expect(await bridge.uiState(), isNot(contains('ui.locale')));
      expect(bridge.uiStateStore['ui.window.size'], '{"w":800}');
    });

    test('rejects non-ui keys and invalid JSON without storing', () async {
      final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
      addTearDown(bridge.dispose);

      await expectLater(
        bridge.setUiState(<String, String?>{'Volume': '0.9'}),
        throwsA(
          isA<FakeBridgeError>().having(
            (FakeBridgeError e) => e.code,
            'code',
            FakeBridgeErrorCode.invalidArgument,
          ),
        ),
      );
      await expectLater(
        bridge.setUiState(<String, String?>{'ui.broken': 'not json'}),
        throwsA(isA<FakeBridgeError>()),
      );
      expect(bridge.uiStateStore, isEmpty);
    });
  });

  group('FakeBridge inspectBackupZip (GAP-B5)', () {
    test(
      'returns the scripted summary and rethrows the scripted error',
      () async {
        final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
        addTearDown(bridge.dispose);
        bridge.backupZipSummary = const ZipArchiveSummary(
          playlists: 1,
          liked: 2,
          smart: 0,
          statsTracks: 0,
          listenFiles: 0,
          hasCollections: true,
          hasStats: false,
          hasSettings: false,
          isSinglePlaylistExport: true,
        );

        final ZipArchiveSummary summary = await bridge.inspectBackupZip(
          '/tmp/one-playlist.zip',
        );
        expect(summary.isSinglePlaylistExport, isTrue);
        expect(summary.playlists, 1);
        expect(summary.liked, 2);

        bridge.backupZipError = StateError('not a zip');
        await expectLater(
          bridge.inspectBackupZip('/tmp/bad.zip'),
          throwsStateError,
        );
      },
    );
  });

  test(
    'projection folds coded reasons and retains output-device-lost',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(seq: 1),
      );
      addTearDown(bridge.dispose);
      final ProviderContainer container = ProviderContainer(
        overrides: [bridgeProvider.overrideWithValue(bridge)],
      );
      addTearDown(container.dispose);

      await _waitFor(
        () =>
            container.read(projectionProvider).status == ProjectionStatus.ready,
        'the projection store to attach',
      );

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          audio: AudioPatch(
            outputChanged: true,
            outputLabel: 'hw:USB',
            bitPerfectStatus: 'Not bit-perfect · software volume is on',
            isDirect: true,
            bitPerfectKind: BitPerfect.notPerfect,
            bitPerfectReasons: <BitPerfectReason>[
              BitPerfectReason.volume,
              BitPerfectReason.equalizer,
            ],
          ),
        ),
      );
      await _waitFor(
        () =>
            container
                .read(projectionProvider)
                .snapshot
                ?.audio
                .bitPerfectReasons ==
            const <BitPerfectReason>[
              BitPerfectReason.volume,
              BitPerfectReason.equalizer,
            ],
        'the coded reasons to fold',
      );

      bridge.emit(
        const ProjectionEvent(
          seq: 3,
          outputDeviceLost: OutputDeviceLost(
            deviceId: 'hw:USB',
            deviceName: 'USB DAC',
          ),
          notice: Notice(
            level: NoticeLevel.error,
            text: 'USB DAC is not available. Choose another output.',
            code: NoticeCode.outputDeviceLost,
            params: <NoticeParam>[
              NoticeParam(key: 'device_id', value: 'hw:USB'),
              NoticeParam(key: 'device_name', value: 'USB DAC'),
            ],
          ),
        ),
      );
      await _waitFor(
        () => container.read(projectionProvider).outputDeviceLost != null,
        'the output-device-lost state',
      );

      final ProjectionState state = container.read(projectionProvider);
      expect(state.outputDeviceLost!.deviceId, 'hw:USB');
      expect(state.outputDeviceLost!.deviceName, 'USB DAC');
      expect(state.notice!.code, NoticeCode.outputDeviceLost);
      expect(state.notice!.param('device_name'), 'USB DAC');
      expect(state.notice!.param('missing'), isNull);
      // The selection is not silently changed: the snapshot audio still names the lost device.
      expect(state.snapshot!.audio.outputLabel, 'hw:USB');
    },
  );
}
