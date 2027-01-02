/// The recap story controller (WP5.7 review r1): family instances must not share
/// request ids or accept each other's answers, and a reopened recap recomputes.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/stats/application/recap_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';
import 'stats_fixtures.dart';

FakeBridge _bridge() =>
    FakeBridge(currentSnapshot: testSnapshot(libraryGeneration: 1));

ProviderContainer _container(FakeBridge bridge) {
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  container.listen(projectionProvider, (_, _) {});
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

/// Waits until the projection applied its snapshot and the fake's broadcast
/// stream has a subscriber, so an emitted answer cannot be dropped (the fake
/// drops events added before its stream is listened to).
Future<void> _readyAndSettled(ProviderContainer container) async {
  await _waitFor(
    () => container.read(projectionProvider).status == ProjectionStatus.ready,
    'the projection snapshot',
  );
  await Future<void>.delayed(const Duration(milliseconds: 30));
}

int _computeCount(FakeBridge bridge) =>
    bridge.calls.where((BridgeCall c) => c.name == 'computeRecap').length;

void main() {
  test(
    'two periods never share a request id or accept each other\'s answer',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      const RecapPeriod y2025 = RecapPeriod.year(2025);
      const RecapPeriod y2026 = RecapPeriod.year(2026);
      final ProviderSubscription<RecapState> sub2025 = container.listen(
        recapControllerProvider(y2025),
        (_, _) {},
      );
      final ProviderSubscription<RecapState> sub2026 = container.listen(
        recapControllerProvider(y2026),
        (_, _) {},
      );
      addTearDown(sub2025.close);
      addTearDown(sub2026.close);
      await _readyAndSettled(container);
      await _waitFor(() => _computeCount(bridge) == 2, 'both computes');

      // The 2026 request ids must differ from 2025's.
      final List<int> requests = bridge.calls
          .where((BridgeCall c) => c.name == 'computeRecap')
          .map(
            (BridgeCall c) =>
                (c.argument! as Map<String, Object>)['request']! as int,
          )
          .toList(growable: false);
      expect(requests, hasLength(2));
      expect(requests[0], isNot(requests[1]));

      // Answering the last (2026) compute must not land in the 2025 controller.
      bridge.answerLastRecap(fixtureSummary(period: y2026));
      await _waitFor(
        () =>
            container.read(recapControllerProvider(y2026)).phase ==
            RecapPhase.ready,
        'the 2026 summary',
      );
      expect(container.read(recapControllerProvider(y2025)).summary, isNull);
      expect(
        container.read(recapControllerProvider(y2026)).summary?.period,
        y2026,
      );
    },
  );

  test(
    'a reopened recap recomputes instead of reusing the cached family',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      final provider = recapControllerProvider(const RecapPeriod.year(2026));
      ProviderSubscription<RecapState> sub = container.listen(
        provider,
        (_, _) {},
      );
      await _readyAndSettled(container);
      await _waitFor(() => _computeCount(bridge) == 1, 'the first compute');
      bridge.answerLastRecap(fixtureYearSummary());
      await _waitFor(
        () => container.read(provider).phase == RecapPhase.ready,
        'the first summary',
      );
      sub.close();
      // autoDispose: with no listener the family instance is gone; listening again
      // must start a fresh compute.
      await Future<void>.delayed(const Duration(milliseconds: 50));
      sub = container.listen(provider, (_, _) {});
      addTearDown(sub.close);
      await _waitFor(
        () => _computeCount(bridge) == 2,
        'the recompute on reopen',
      );
    },
  );

  test(
    'an answer for another period is dropped even on a matching id',
    () async {
      final FakeBridge bridge = _bridge();
      final ProviderContainer container = _container(bridge);
      const RecapPeriod period = RecapPeriod.year(2026);
      final ProviderSubscription<RecapState> sub = container.listen(
        recapControllerProvider(period),
        (_, _) {},
      );
      addTearDown(sub.close);
      await _waitFor(() => _computeCount(bridge) == 1, 'the compute');
      final int request =
          (bridge.calls.last.argument! as Map<String, Object>)['request']!
              as int;
      // A mismatched summary arrives under this request's id.
      await _readyAndSettled(container);
      bridge.recapSummaries[request] = fixtureSummary(
        period: const RecapPeriod.year(2025),
      );
      bridge.emit(
        ProjectionEvent(
          seq: 2,
          recapReady: RecapReady(request: request, period: period),
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 50));
      expect(container.read(recapControllerProvider(period)).summary, isNull);
      expect(
        container.read(recapControllerProvider(period)).phase,
        RecapPhase.loading,
      );
    },
  );
}
