/// The projection store (O-05): snapshot first, then events in `seq` order, and a fresh
/// snapshot on a gap or on the bridge's resync marker. The fake bridge makes every window
/// deterministic: nothing here waits on a timer or the FFI.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../support/fake_bridge.dart';

const Track _track = Track(
  key: '/music/one.flac',
  title: 'One',
  artist: 'Artist',
  album: 'Album',
  durationS: 180,
);

/// Waits for [condition] using microtask turns only: the store has no timers.
Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 200; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(Duration.zero);
  }
  fail('timed out waiting for $what');
}

Future<void> _settle(ProviderContainer container) => _waitFor(
  () => container.read(projectionProvider).status != ProjectionStatus.loading,
  'the projection store to attach',
);

ProviderContainer _container(FakeBridge bridge) {
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  return container;
}

void main() {
  test(
    'applies the snapshot, then the events buffered while it was in flight',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(seq: 1),
      );
      addTearDown(bridge.dispose);
      bridge.holdSnapshots();
      final ProviderContainer container = _container(bridge);

      expect(
        container.read(projectionProvider).status,
        ProjectionStatus.loading,
      );
      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          currentChanged: true,
          current: _track,
          playing: true,
          durationS: 180,
        ),
      );
      bridge.emit(
        const ProjectionEvent(
          seq: 3,
          queue: QueueState(
            revision: 1,
            playNextLen: 1,
            sourceLen: 1,
            playNextPos: 0,
            shuffle: false,
            repeat: RepeatMode.all,
            canNext: true,
            canPrevious: false,
          ),
        ),
      );

      bridge.releaseSnapshot(testSnapshot(seq: 1));
      await _settle(container);

      final AppSnapshot snapshot = container.read(projectionProvider).snapshot!;
      expect(snapshot.seq, 3);
      expect(snapshot.playback.current?.title, 'One');
      expect(snapshot.playback.playing, isTrue);
      expect(snapshot.queue.revision, 1);
      expect(snapshot.queue.repeat, RepeatMode.all);
      expect(bridge.snapshotCalls, 1);
    },
  );

  test('drops buffered events the snapshot already covers', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 5));
    addTearDown(bridge.dispose);
    bridge.holdSnapshots();
    final ProviderContainer container = _container(bridge);

    // Both events predate the snapshot, which will carry seq 5.
    bridge.emit(const ProjectionEvent(seq: 4, playing: true));
    bridge.emit(const ProjectionEvent(seq: 5, playing: true));

    bridge.releaseSnapshot(testSnapshot(seq: 5));
    await _settle(container);

    expect(
      container.read(projectionProvider).snapshot!.playback.playing,
      isFalse,
    );
    expect(bridge.snapshotCalls, 1);
  });

  test('a sequence gap re-takes the snapshot instead of guessing', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);
    expect(bridge.snapshotCalls, 1);

    bridge.setSnapshot(testSnapshot(seq: 10, playing: true));
    bridge.emit(const ProjectionEvent(seq: 9)); // expected 2
    await _waitFor(() => bridge.snapshotCalls == 2, 'the resync snapshot');
    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 10,
      'the fresh snapshot to apply',
    );

    expect(
      container.read(projectionProvider).snapshot!.playback.playing,
      isTrue,
    );
  });

  test('the bridge resync marker re-takes the snapshot', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);

    bridge.setSnapshot(testSnapshot(seq: 2, playing: true));
    bridge.emit(const ProjectionEvent(seq: 0, resyncRequired: true));
    await _waitFor(() => bridge.snapshotCalls == 2, 'the resync snapshot');
    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 2,
      'the fresh snapshot to apply',
    );
  });

  test('a position tick updates the notifier, not the snapshot', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1, positionS: 3),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);

    bridge.emit(const ProjectionEvent(seq: 2, positionS: 42));
    await _waitFor(
      () => container.read(playbackPositionProvider).value == 42,
      'the position tick',
    );
    // The snapshot itself is untouched: no provider rebuilt for a tick.
    expect(container.read(projectionProvider).snapshot!.playback.positionS, 3);

    // The applied sequence still advanced, so the next event is not mistaken for a gap.
    bridge.emit(const ProjectionEvent(seq: 3, playing: true));
    await _waitFor(
      () =>
          container.read(projectionProvider).snapshot?.playback.playing ??
          false,
      'the playback event',
    );
    expect(bridge.snapshotCalls, 1);
  });

  test('library and settings events update their generation', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 7,
          albumCount: 3,
          trackCount: 30,
          restoredFromBackup: false,
        ),
        settingsChanged: true,
      ),
    );
    await _waitFor(
      () => container.read(libraryGenerationProvider) == 7,
      'the library event',
    );

    final AppSnapshot snapshot = container.read(projectionProvider).snapshot!;
    expect(snapshot.libraryMeta.generation, 7);
    expect(snapshot.settingsGeneration, 1);
    expect(container.read(libraryGenerationProvider), 7);
  });
}
