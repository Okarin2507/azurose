/// Settings writes (UX_SPEC §6): a toggle saves the whole struct with every other field
/// preserved (including hidden YTM and token fields), and engine-owned fields additionally
/// send their dedicated command.
library;

import 'package:azurose/app/router.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/features/settings/application/settings_controller.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/fake_bridge.dart';
import '../../support/pump_app.dart';

void main() {
  testWidgets('a switch saves the whole struct, preserving every other field', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );

    // Distinctive values everywhere, including fields Settings never shows (UX_SPEC §6.6,
    // §6.4): a save that dropped any of them would reset it to the Rust default.
    final AppSettings seeded = AppSettings.defaults().copyWith(
      volume: 0.25,
      librarySort: 'year_desc',
      replayGain: ReplayGainMode.album,
      crossfadeSeconds: 8,
      eqPreset: 'BASS',
      eqGains: <double>[1.5, -2.5],
      libraryFolders: <String>['/music/a', '/music/b'],
      discogsToken: 'discogs-secret',
      theaudiodbKey: 'taudb-secret',
      fanartKey: 'fanart-secret',
      discordClientId: 'client-123',
      minimizeToTray: true,
      ytmEnabled: true,
      ytmQuality: YtmQuality.low,
      ytmVideoAutoplay: true,
      ytmVideoMaxHeight: YtmVideoMaxHeight.p480,
      recapSeenMonth: '2026-11',
      recapSeenYear: 2026,
      miniX: 41,
      miniY: 42,
      libraryView: 'tracks',
    );
    bridge.appSettings = seeded;

    containerOf(tester).read(routerProvider).go('/settings/library');
    await tester.pumpAndSettle();
    expect(find.text('Watch folders for changes'), findsOneWidget);

    final Finder watchSwitch = find.descendant(
      of: find.ancestor(
        of: find.text('Watch folders for changes'),
        matching: find.byType(SwitchListTile),
      ),
      matching: find.byType(Switch),
    );
    await tester.tap(watchSwitch);
    await tester.pumpAndSettle();

    final AppSettings saved = bridge.appSettings;
    expect(saved.watchFolders, isFalse, reason: 'the tapped switch flipped');
    expect(
      saved,
      seeded.copyWith(watchFolders: false),
      reason: 'every other field round-tripped unchanged',
    );
    final BridgeCall saveCall = bridge.calls.singleWhere(
      (BridgeCall call) => call.name == 'saveSettings',
    );
    expect(saveCall.argument, seeded.copyWith(watchFolders: false));
  });

  testWidgets('ReplayGain segmented sends the dedicated command and saves', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = await pumpApp(
      tester,
      size: const Size(1920, 1080),
    );
    containerOf(tester).read(routerProvider).go('/settings/playback');
    await tester.pumpAndSettle();

    await tester.tap(find.text('Album'));
    await tester.pumpAndSettle();

    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'setReplayGain'),
      hasLength(1),
    );
    expect(
      (bridge.calls
          .singleWhere((BridgeCall c) => c.name == 'setReplayGain')
          .argument),
      ReplayGainMode.album,
    );
    expect(bridge.appSettings.replayGain, ReplayGainMode.album);
  });

  test('the controller reverts optimistic state when the save fails', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    bridge.appSettings = AppSettings.defaults();
    final SettingsController controller = container.read(
      settingsControllerProvider.notifier,
    );
    await container.read(settingsControllerProvider.future);

    final bool ok = await controller.save(
      AppSettings.defaults().copyWith(watchFolders: false),
    );
    expect(ok, isTrue);
    expect(bridge.appSettings.watchFolders, isFalse);

    bridge.saveSettingsError = StateError('disk full');
    final AppSettings before = container
        .read(settingsControllerProvider)
        .value!;
    final bool failed = await controller.save(
      before.copyWith(watchFolders: true),
    );
    expect(failed, isFalse);
    expect(
      container.read(settingsControllerProvider).value,
      before,
      reason: 'optimistic state reverts so the surface can offer Retry',
    );
    expect(
      bridge.appSettings.watchFolders,
      isFalse,
      reason: 'nothing was stored',
    );
  });
}
