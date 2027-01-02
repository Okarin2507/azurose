/// WP5.16d Dart surface: coded notices (GAP-E6), coded not-bit-perfect reasons (GAP-E8), and
/// output-device-lost (GAP-E9) through the projection store (no FFI).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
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
