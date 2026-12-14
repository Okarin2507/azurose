/// WP5.11 parity: output device select and refresh (Appendix B "volume, mute,
/// device select/refresh").
///
/// Opening Settings → Audio output re-queries the backend list; choosing a row
/// sends the opaque device id back. The icons and the chip had tests, the
/// device controls did not.
@TestOn('vm')
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';
import '../support/pump_app.dart';

const PlatformState _platform = PlatformState(
  devices: <DeviceOption>[
    DeviceOption(id: 'hw:1,0', label: 'DAC', isDirect: true),
    DeviceOption(id: 'alsa_shared', label: 'Speakers', isDirect: false),
  ],
);

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall call) => call.name == name).toList();

void main() {
  testWidgets(
    'opening the audio group refreshes and a pick selects the device',
    (WidgetTester tester) async {
      final FakeBridge bridge = await pumpApp(
        tester,
        size: const Size(1920, 1080),
        snapshot: testSnapshot(platform: _platform),
      );
      containerOf(tester).read(routerProvider).go('/settings/audio');
      await tester.pumpAndSettle();

      expect(_calls(bridge, 'refreshDevices'), hasLength(1));
      expect(find.text('DAC · Bit-perfect'), findsWidgets);

      await tester.tap(find.byType(DropdownMenu<String>));
      await tester.pumpAndSettle();
      await tester.tap(find.text('DAC · Bit-perfect').last);
      await tester.pumpAndSettle();

      final List<BridgeCall> selected = _calls(bridge, 'selectOutput');
      expect(selected, hasLength(1));
      expect(selected.single.argument, 'hw:1,0');
    },
  );
}
