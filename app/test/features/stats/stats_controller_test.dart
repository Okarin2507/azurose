/// The Stats controller (WP5.7): period computes land after `RecapReady`, listens
/// changes reload, the due card offers/dismisses, import banners clear, and the
/// history tools dispatch to the bridge.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/stats/application/stats_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';
import 'stats_fixtures.dart';

FakeBridge _bridge({int listensTotal = 340, bool listeningStats = true}) {
  final FakeBridge bridge = FakeBridge(
    currentSnapshot: testSnapshot(libraryGeneration: 1),
  );
  bridge.listensTotalValue = listensTotal;
  bridge.appSettings = AppSettings.defaults().copyWith(
    listeningStats: listeningStats,
  );
  return bridge;
}

ProviderContainer _container(FakeBridge bridge) {
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  // Activate the projection store and the stats controller.
  container.listen(projectionProvider, (_, _) {});
  container.listen(statsControllerProvider, (_, _) {});
  return container;
}

Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 300; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(const Duration(milliseconds: 5));
  }
  fail('timed out waiting for $what');
}

List<BridgeCall> _calls(FakeBridge bridge, String name) =>
    bridge.calls.where((BridgeCall c) => c.name == name).toList();

void main() {
  test('the first compute lands its summary after RecapReady', () async {
    final FakeBridge bridge = _bridge();
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => _calls(bridge, 'computeRecap').isNotEmpty,
      'the initial compute',
    );
    final RecapSummary summary = fixtureSummary();
    bridge.answerLastRecap(summary);
    await _waitFor(
      () => container.read(statsControllerProvider).summary != null,
      'the summary',
    );
    final StatsState state = container.read(statsControllerProvider);
    expect(state.summary, same(summary));
    expect(state.period, const RecapPeriod.last4Weeks());
    expect(state.totalListens, 340);
    expect(state.listeningStatsOn, isTrue);
    expect(state.failed, isFalse);
  });

  test(
    'a period change computes the new period and drops the stale answer',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      await _waitFor(
        () => _calls(bridge, 'computeRecap').isNotEmpty,
        'the initial compute',
      );
      container
          .read(statsControllerProvider.notifier)
          .setPeriod(const RecapPeriod.thisWeek());
      await _waitFor(
        () => _calls(bridge, 'computeRecap').length == 2,
        'the second compute',
      );
      final RecapSummary week = fixtureSummary(
        period: const RecapPeriod.thisWeek(),
      );
      bridge.answerLastRecap(week);
      await _waitFor(
        () =>
            container.read(statsControllerProvider).summary?.period ==
            const RecapPeriod.thisWeek(),
        'the week summary',
      );
      expect(
        container.read(statsControllerProvider).period,
        const RecapPeriod.thisWeek(),
      );
    },
  );

  test('a listens change recomputes the open period', () async {
    final FakeBridge bridge = _bridge();
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => _calls(bridge, 'computeRecap').isNotEmpty,
      'the initial compute',
    );
    bridge.answerLastRecap(fixtureSummary());
    await _waitFor(
      () => container.read(statsControllerProvider).summary != null,
      'the summary',
    );
    bridge.listensTotalValue = 341;
    bridge.emitListensChanged(version: 2, count: 341);
    await _waitFor(
      () => _calls(bridge, 'computeRecap').length == 2,
      'the reload compute',
    );
  });

  test('a due recap announced before Stats opens is offered without throwing', () async {
    final FakeBridge bridge = _bridge();
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    container.listen(projectionProvider, (_, _) {});
    await _waitFor(
      () => container.read(projectionProvider).status == ProjectionStatus.ready,
      'the projection snapshot',
    );
    const RecapPeriod due = RecapPeriod.month(2026, 2);
    bridge.emitRecapDue(due);
    await _waitFor(
      () => container.read(projectionProvider).recapDue == due,
      'the due in projection state',
    );
    // Stats opens only now: build() must offer the already-announced due recap.
    container.listen(statsControllerProvider, (_, _) {});
    await _waitFor(
      () => container.read(statsControllerProvider).recapDue == due,
      'the due offer',
    );
  });

  test('a due recap offers its card and dismissing marks it seen', () async {
    final FakeBridge bridge = _bridge();
    final ProviderContainer container = _container(bridge);
    const RecapPeriod due = RecapPeriod.month(2026, 2);
    await _waitFor(
      () => container.read(projectionProvider).status == ProjectionStatus.ready,
      'the projection snapshot',
    );
    bridge.emitRecapDue(due);
    await _waitFor(
      () => container.read(statsControllerProvider).recapDue == due,
      'the due offer',
    );
    bridge.answerLastRecap(fixtureSummary(period: due));
    await _waitFor(
      () => container.read(statsControllerProvider).dueSummary != null,
      'the due summary',
    );
    await container.read(statsControllerProvider.notifier).dismissDue();
    expect(bridge.markedRecapSeen, <RecapPeriod>[due]);
    expect(container.read(statsControllerProvider).recapDue, isNull);
  });

  test('completing the due period in the story clears the card', () async {
    final FakeBridge bridge = _bridge();
    final ProviderContainer container = _container(bridge);
    const RecapPeriod due = RecapPeriod.month(2026, 2);
    await _waitFor(
      () => container.read(projectionProvider).status == ProjectionStatus.ready,
      'the projection snapshot',
    );
    bridge.emitRecapDue(due);
    await _waitFor(
      () => container.read(statsControllerProvider).recapDue == due,
      'the due offer',
    );
    container.read(statsControllerProvider.notifier).completeDue(due);
    expect(container.read(statsControllerProvider).recapDue, isNull);
    // The story owns the seen marker; completing locally must not send one.
    expect(bridge.markedRecapSeen, isEmpty);
  });

  test('import shows its banner until ListenImportDone lands', () async {
    final FakeBridge bridge = _bridge(listensTotal: 0);
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => _calls(bridge, 'computeRecap').isNotEmpty,
      'the initial compute',
    );
    final StatsController controller = container.read(
      statsControllerProvider.notifier,
    );
    expect(
      await controller.importHistory(<String>['/exports/spotify.json']),
      isTrue,
    );
    expect(
      container.read(statsControllerProvider).importingFile,
      'spotify.json',
    );
    const ListenImportDone done = ListenImportDone(
      files: <ImportFileReport>[
        ImportFileReport(name: 'spotify.json', listens: 500, skipped: 3),
      ],
      added: 490,
      duplicates: 10,
      matched: 120,
    );
    bridge.emitImportDone(done);
    await _waitFor(
      () => container.read(statsControllerProvider).importingFile == null,
      'the banner to clear',
    );
    expect(container.read(statsControllerProvider).lastImport, same(done));
  });

  test('turning history on saves the flipped setting', () async {
    final FakeBridge bridge = _bridge(listeningStats: false);
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => container.read(statsControllerProvider).listeningStatsOn == false,
      'the settings read',
    );
    final StatsController controller = container.read(
      statsControllerProvider.notifier,
    );
    expect(await controller.turnOnHistory(), isTrue);
    expect(bridge.appSettings.listeningStats, isTrue);
    expect(container.read(statsControllerProvider).listeningStatsOn, isTrue);
    expect(_calls(bridge, 'saveSettings'), hasLength(1));
  });

  test('clearing one source dispatches the per-source clear', () async {
    final FakeBridge bridge = _bridge();
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => _calls(bridge, 'computeRecap').isNotEmpty,
      'the initial compute',
    );
    final StatsController controller = container.read(
      statsControllerProvider.notifier,
    );
    expect(await controller.clearSource(ListenSource.spotify), isTrue);
    expect(
      _calls(bridge, 'clearListensSource').single.argument,
      ListenSource.spotify,
    );
  });

  test('a failed compute lands in the error state', () async {
    final FakeBridge bridge = _bridge()..failStats = true;
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => container.read(statsControllerProvider).failed,
      'the failure',
    );
    expect(container.read(statsControllerProvider).summary, isNull);
  });

  test(
    'recapSummary failing after an earlier summary lands in the error state',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      await _waitFor(
        () => _calls(bridge, 'computeRecap').isNotEmpty,
        'the initial compute',
      );
      bridge.answerLastRecap(fixtureSummary());
      await _waitFor(
        () => container.read(statsControllerProvider).summary != null,
        'the initial summary',
      );
      container
          .read(statsControllerProvider.notifier)
          .setPeriod(const RecapPeriod.thisWeek());
      await _waitFor(
        () => _calls(bridge, 'computeRecap').length == 2,
        'the second compute',
      );
      // computeRecap succeeded; now recapSummary throws when RecapReady lands.
      final Map<String, Object> args =
          _calls(bridge, 'computeRecap').last.argument! as Map<String, Object>;
      final int reqId = args['request']! as int;
      bridge.failStats = true;
      bridge.emitRecapReady(reqId, period: const RecapPeriod.thisWeek());
      await _waitFor(
        () => container.read(statsControllerProvider).failed,
        'the recapSummary failure',
      );
      final StatsState state = container.read(statsControllerProvider);
      expect(state.pending, isFalse);
      expect(state.showProgress, isFalse);
      expect(state.failed, isTrue);
    },
  );

  test(
    'recapSummary returning null for a period request lands in the error state',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      await _waitFor(
        () => _calls(bridge, 'computeRecap').isNotEmpty,
        'the initial compute',
      );
      final Map<String, Object> args =
          _calls(bridge, 'computeRecap').last.argument! as Map<String, Object>;
      final int reqId = args['request']! as int;
      // Do not populate recapSummaries[reqId], so recapSummary returns null.
      bridge.emitRecapReady(reqId);
      await _waitFor(
        () => container.read(statsControllerProvider).failed,
        'the null-summary failure',
      );
      final StatsState state = container.read(statsControllerProvider);
      expect(state.pending, isFalse);
      expect(state.showProgress, isFalse);
      expect(state.failed, isTrue);
    },
  );

  test(
    'a failed lifetime compute clears pending state so History can retry',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      await _waitFor(
        () => _calls(bridge, 'computeRecap').isNotEmpty,
        'the initial compute',
      );
      bridge.answerLastRecap(fixtureSummary());
      await _waitFor(
        () => container.read(statsControllerProvider).summary != null,
        'the initial summary',
      );
      final StatsController controller = container.read(
        statsControllerProvider.notifier,
      );
      bridge.failStats = true;
      controller.setTab(StatsTab.history);
      await _waitFor(
        () => _calls(bridge, 'computeRecap').length == 2,
        'the failed lifetime compute',
      );
      // Let the failed future settle and clear _pendingLifetimeRequest.
      await Future<void>.delayed(const Duration(milliseconds: 20));
      bridge.failStats = false;
      controller.setTab(StatsTab.overview);
      controller.setTab(StatsTab.history);
      await _waitFor(
        () => _calls(bridge, 'computeRecap').length == 3,
        'the retried lifetime compute',
      );
      bridge.answerLastRecap(fixtureLifetimeSummary());
      await _waitFor(
        () => container.read(statsControllerProvider).lifetimeSources != null,
        'the lifetime sources',
      );
    },
  );
}
