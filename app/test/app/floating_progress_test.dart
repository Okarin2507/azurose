import 'package:azurose/app/shell/background_jobs_banner.dart';
import 'package:azurose/app/shell/scan_banner.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/l10n/gen/app_localizations.dart';
import 'package:azurose/core/state/background_jobs_controller.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose_ui/azurose_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/fake_bridge.dart';

void main() {
  Widget wrap(FakeBridge bridge, Widget child) => ProviderScope(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
    child: MaterialApp(
      theme: buildTheme(
        seed: const Color(0xFF4C7EFF),
        brightness: Brightness.dark,
      ),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      home: Scaffold(body: Center(child: child)),
    ),
  );

  testWidgets('ScanBanner cancels ReplayGain via cancelReplayGain', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    await tester.pumpWidget(wrap(bridge, const ScanBanner()));
    await tester.pump();

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        scanProgress: ScanProgress(phase: 'replaygain', scanned: 3, total: 10),
      ),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.text('30%'), findsOneWidget);
    await tester.tap(find.text('Cancel scan'));
    await tester.pump();

    expect(
      bridge.calls.any((BridgeCall c) => c.name == 'cancelReplayGain'),
      isTrue,
    );
    expect(bridge.calls.any((BridgeCall c) => c.name == 'cancelScan'), isFalse);
  });

  testWidgets('ReplayGain scan preserves MissingTracks banner state', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);

    container.read(projectionProvider);
    await tester.pump();

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        missingTracks: MissingTracks(count: 2, roots: <String>['/music']),
      ),
    );
    await tester.pump();
    expect(container.read(projectionProvider).missingTracks?.count, 2);

    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        scanProgress: ScanProgress(phase: 'replaygain', scanned: 1, total: 5),
      ),
    );
    await tester.pump();
    expect(container.read(projectionProvider).missingTracks?.count, 2);

    bridge.emit(const ProjectionEvent(seq: 4, scanFinishedCancelled: false));
    await tester.pump();
    expect(container.read(projectionProvider).missingTracks?.count, 2);
  });

  testWidgets('BackgroundJobsBanner shows and clears active jobs', (
    WidgetTester tester,
  ) async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot());
    addTearDown(bridge.dispose);

    await tester.pumpWidget(wrap(bridge, const BackgroundJobsBanner()));
    await tester.pump();
    expect(find.byType(StatusBannerCard), findsNothing);

    final ProviderContainer container = ProviderScope.containerOf(
      tester.element(find.byType(BackgroundJobsBanner)),
    );
    container
        .read(backgroundJobsProvider.notifier)
        .start(
          id: BackgroundJobIds.listenImport,
          title: 'Importing history.json…',
        );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));

    expect(find.byType(StatusBannerCard), findsOneWidget);
    expect(find.text('Importing history.json…'), findsOneWidget);

    container
        .read(backgroundJobsProvider.notifier)
        .finish(BackgroundJobIds.listenImport);
    await tester.pump();
    expect(find.byType(StatusBannerCard), findsNothing);
  });
}
