/// The projection store (O-05): the stream's snapshot item first, then events in `seq` order, and
/// a resync item that replaces the state. The fake bridge makes every window deterministic:
/// nothing here waits on a timer or the FFI.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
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
    'applies the stream snapshot first, then folds the events in order',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(seq: 1),
      );
      addTearDown(bridge.dispose);
      final ProviderContainer container = _container(bridge);

      expect(
        container.read(projectionProvider).status,
        ProjectionStatus.loading,
      );
      await _settle(container);
      expect(container.read(projectionProvider).snapshot!.seq, 1);
      // The store subscribes once and never asks for a second, out-of-band snapshot.
      expect(bridge.eventsCalls, 1);
      expect(bridge.calls, isEmpty);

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

      await _waitFor(
        () => container.read(projectionProvider).snapshot?.seq == 3,
        'the folded events',
      );

      final AppSnapshot snapshot = container.read(projectionProvider).snapshot!;
      expect(snapshot.seq, 3);
      expect(snapshot.playback.current?.title, 'One');
      expect(snapshot.playback.playing, isTrue);
      expect(snapshot.queue.revision, 1);
      expect(snapshot.queue.repeat, RepeatMode.all);
    },
  );

  test('drops items the snapshot already covers', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 5));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);

    // Both predate the snapshot, which already carries seq 5.
    bridge.emit(const ProjectionEvent(seq: 4, playing: true));
    bridge.emit(const ProjectionEvent(seq: 5, playing: true));
    bridge.emit(
      const ProjectionEvent(
        seq: 6,
        queue: QueueState(
          revision: 2,
          playNextLen: 0,
          sourceLen: 1,
          playNextPos: 0,
          shuffle: false,
          repeat: RepeatMode.off,
          canNext: false,
          canPrevious: false,
        ),
      ),
    );

    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 6,
      'the event after the stale pair',
    );

    final AppSnapshot snapshot = container.read(projectionProvider).snapshot!;
    expect(snapshot.playback.playing, isFalse);
    expect(snapshot.queue.revision, 2);
    expect(bridge.eventsCalls, 1);
  });

  test('a sequence gap re-subscribes and takes the new snapshot', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);
    expect(bridge.eventsCalls, 1);

    bridge.setSnapshot(testSnapshot(seq: 10, playing: true));
    bridge.emit(const ProjectionEvent(seq: 9)); // expected 2
    await _waitFor(() => bridge.eventsCalls == 2, 'the re-subscribe');
    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 10,
      'the fresh snapshot item',
    );

    expect(
      container.read(projectionProvider).snapshot!.playback.playing,
      isTrue,
    );

    // The new snapshot's seq is the floor for the events that follow.
    bridge.emit(const ProjectionEvent(seq: 11, playing: false));
    await _waitFor(
      () =>
          container.read(projectionProvider).snapshot?.playback.playing ==
          false,
      'the event after the re-subscribe',
    );
    expect(bridge.eventsCalls, 2);
  });

  test('a resync item replaces the state from its snapshot', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1, libraryGeneration: 1),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);

    bridge.emitResync(
      testSnapshot(
        seq: 5,
        playing: true,
        durationS: 180,
        libraryGeneration: 9,
        albumCount: 3,
      ),
      skipped: 4,
    );
    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 5,
      'the resync snapshot',
    );

    final AppSnapshot snapshot = container.read(projectionProvider).snapshot!;
    expect(snapshot.playback.playing, isTrue);
    expect(snapshot.playback.durationS, 180);
    expect(snapshot.libraryMeta.generation, 9);
    expect(snapshot.libraryMeta.albumCount, 3);
    expect(container.read(libraryGenerationProvider), 9);
    // A resync replaces the state in place; it does not restart the stream.
    expect(bridge.eventsCalls, 1);

    bridge.emit(const ProjectionEvent(seq: 6, playing: false));
    await _waitFor(
      () =>
          container.read(projectionProvider).snapshot?.playback.playing ==
          false,
      'the event after the resync',
    );
  });

  test('a position tick updates the notifier, not the snapshot', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1, positionS: 3),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);
    expect(container.read(playbackPositionProvider).value, 3);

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
    expect(bridge.eventsCalls, 1);
  });

  test('a stream end is a failure, and reconnect re-subscribes', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);

    await bridge.endEvents();
    await _waitFor(
      () =>
          container.read(projectionProvider).status == ProjectionStatus.failed,
      'the failed state',
    );

    container.read(projectionProvider.notifier).reconnect();
    await _waitFor(() => bridge.eventsCalls == 2, 'the new subscription');
    await _waitFor(
      () => container.read(projectionProvider).status == ProjectionStatus.ready,
      'the fresh snapshot',
    );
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

  test('platform events fold into the snapshot platform state', () async {
    final FakeBridge bridge = FakeBridge(currentSnapshot: testSnapshot(seq: 1));
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);
    expect(
      container.read(projectionProvider).snapshot!.platform.devices,
      isEmpty,
    );

    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        devices: <DeviceOption>[
          DeviceOption(id: 'pipewire', label: 'PipeWire', isDirect: false),
          DeviceOption(id: 'hw:1', label: 'USB DAC', isDirect: true),
        ],
        directStatus: DirectStatus(
          audioDevice: 'hw:1',
          bitPerfectStatus: 'Bit-perfect · 96 kHz · 24-bit · S32_LE',
          bitPerfectKind: BitPerfect.perfect,
          directActive: true,
          directVolumeHint: '',
          audioPath: AudioPath(
            output: AudioFormat(format: 'S32_LE', rate: 96000, channels: 2),
          ),
        ),
        accent: AccentState(
          palette: CoverPalette(accent: 0x112233, glow: 0x445566, vivid: true),
          trackId: '/music/one.flac',
        ),
        systemDark: true,
        trayAvailable: false,
        power: PowerTier(
          profile: PowerProfile.powerSaver,
          tier: RenderTier(
            enableAnimations: false,
            pollIntervalMs: 2000,
            scanThreads: 1,
          ),
        ),
      ),
    );
    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 2,
      'the platform event',
    );

    final PlatformState platform = container
        .read(projectionProvider)
        .snapshot!
        .platform;
    expect(platform.devices, hasLength(2));
    expect(platform.devices.last.isDirect, isTrue);
    expect(platform.directStatus?.bitPerfectKind, BitPerfect.perfect);
    expect(platform.directStatus?.audioPath.output?.rate, 96000);
    expect(platform.accent?.palette?.accent, 0x112233);
    expect(platform.accent?.trackId, '/music/one.flac');
    expect(platform.systemDark, isTrue);
    expect(platform.trayAvailable, isFalse);
    expect(platform.power?.profile, PowerProfile.powerSaver);
    expect(platform.power?.tier.enableAnimations, isFalse);
  });

  test('a cleared stream info replaces, not merges', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(
        seq: 1,
        platform: const PlatformState(
          streamInfo: StreamInfo(
            key: 'ytm:x',
            codec: 'opus',
            bitrateKbps: 128,
            sampleRate: 48000,
          ),
        ),
      ),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);
    expect(
      container.read(projectionProvider).snapshot!.platform.streamInfo?.key,
      'ytm:x',
    );

    bridge.emit(const ProjectionEvent(seq: 2, streamInfoChanged: true));
    await _waitFor(
      () => container.read(projectionProvider).snapshot?.seq == 2,
      'the stream clear',
    );
    expect(
      container.read(projectionProvider).snapshot!.platform.streamInfo,
      isNull,
    );
  });

  test('a terminal item before the snapshot ends the app cleanly', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1),
      startsStopped: true,
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _waitFor(
      () => container.read(projectionProvider).engineStopped,
      'the terminal engineStopped item',
    );
    final ProjectionState state = container.read(projectionProvider);
    expect(state.status, ProjectionStatus.stopped);
    expect(state.engineStopped, isTrue);
    expect(state.snapshot, isNull);
    expect(bridge.eventsCalls, 1);
    // The stream ended after the terminal item; that must not turn into a failure.
    await Future<void>.delayed(Duration.zero);
    expect(container.read(projectionProvider).status, ProjectionStatus.stopped);
  });

  test(
    'scan progress, finish and artist pictures fold into the state',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(seq: 1),
      );
      addTearDown(bridge.dispose);
      final ProviderContainer container = _container(bridge);
      await _settle(container);

      bridge.emit(
        const ProjectionEvent(
          seq: 2,
          scanProgress: ScanProgress(phase: 'scanning', scanned: 3, total: 10),
        ),
      );
      await _waitFor(
        () => container.read(projectionProvider).scanProgress?.scanned == 3,
        'the scan progress',
      );
      expect(container.read(projectionProvider).scanFinishedCancelled, isNull);

      bridge.emit(const ProjectionEvent(seq: 3, scanFinishedCancelled: true));
      await _waitFor(
        () => container.read(projectionProvider).scanFinishedCancelled == true,
        'the cancelled finish',
      );
      expect(
        container.read(projectionProvider).scanProgress,
        isNull,
        reason: 'a finished scan clears the running progress',
      );

      bridge.emit(
        const ProjectionEvent(
          seq: 4,
          artistPictureChanged: ArtistPictureChanged(
            artistKey: 'artist',
            path: '/music/pic.png',
            custom: true,
          ),
        ),
      );
      await _waitFor(
        () =>
            container.read(projectionProvider).artistPictureChanged?.path ==
            '/music/pic.png',
        'the artist picture event',
      );
    },
  );

  test(
    'YouTube Music snapshot fields fold into the projection store',
    () async {
      final FakeBridge bridge = FakeBridge(
        currentSnapshot: testSnapshot(
          seq: 1,
          ytmCompiled: true,
          ytmAuth: const YtmAuthState(
            signedIn: true,
            accountName: 'Listener',
            authEpoch: 4,
          ),
          ytmResolving: 'ytm:dQw4w9WgXcQ',
          ytmVideo: const YtmVideoInfo(
            key: 'ytm:dQw4w9WgXcQ',
            available: true,
            loading: false,
            shown: true,
            aspect: 1.5,
          ),
        ),
      );
      addTearDown(bridge.dispose);
      final ProviderContainer container = _container(bridge);
      await _settle(container);

      final ProjectionState state = container.read(projectionProvider);
      expect(state.ytmCompiled, isTrue);
      expect(state.ytmAuth.signedIn, isTrue);
      expect(state.ytmAuth.accountName, 'Listener');
      expect(state.ytmAuth.authEpoch, 4);
      expect(state.ytmResolving, 'ytm:dQw4w9WgXcQ');
      expect(state.ytmVideo.available, isTrue);
      expect(state.ytmVideo.shown, isTrue);
      expect(state.ytmVideo.aspect, 1.5);
      expect(state.snapshot!.ytmAuth.accountName, 'Listener');
      expect(state.snapshot!.ytmResolving, 'ytm:dQw4w9WgXcQ');
      expect(state.snapshot!.ytmVideo.shown, isTrue);
    },
  );

  test('YouTube Music events update auth, resolving and video state', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(seq: 1, ytmCompiled: true),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);
    await _settle(container);
    expect(container.read(projectionProvider).ytmAuth.signedIn, isFalse);
    expect(container.read(projectionProvider).ytmResolving, isNull);

    bridge.emit(const ProjectionEvent(seq: 2, ytmAuthImporting: true));
    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        ytmAuth: YtmAuthState(
          signedIn: true,
          accountName: 'Listener',
          authEpoch: 2,
        ),
      ),
    );
    bridge.emit(
      const ProjectionEvent(
        seq: 4,
        ytmResolvingChanged: true,
        ytmResolving: 'ytm:dQw4w9WgXcQ',
      ),
    );
    bridge.emit(
      const ProjectionEvent(
        seq: 5,
        ytmVideo: YtmVideoInfo(
          key: 'ytm:dQw4w9WgXcQ',
          available: true,
          loading: true,
        ),
      ),
    );
    await _waitFor(
      () =>
          container.read(projectionProvider).ytmVideo.loading &&
          container.read(projectionProvider).ytmResolving != null,
      'the YouTube Music events',
    );

    ProjectionState state = container.read(projectionProvider);
    expect(state.ytmCompiled, isTrue);
    expect(state.ytmAuth.signedIn, isTrue);
    expect(state.ytmAuth.accountName, 'Listener');
    expect(
      state.ytmAuth.authImporting,
      isTrue,
      reason: 'AuthUpdated preserves the running import flag',
    );
    expect(state.ytmResolving, 'ytm:dQw4w9WgXcQ');
    expect(state.ytmVideo.key, 'ytm:dQw4w9WgXcQ');
    // The snapshot slice stays in step with the dedicated YTM fields after every event.
    expect(state.snapshot!.ytmAuth.signedIn, isTrue);
    expect(state.snapshot!.ytmAuth.authImporting, isTrue);
    expect(state.snapshot!.ytmResolving, 'ytm:dQw4w9WgXcQ');
    expect(state.snapshot!.ytmVideo.loading, isTrue);

    bridge.emit(const ProjectionEvent(seq: 6, ytmAuthImporting: false));
    bridge.emit(const ProjectionEvent(seq: 7, ytmResolvingChanged: true));
    bridge.emit(const ProjectionEvent(seq: 8, ytmVideo: YtmVideoInfo()));
    await _waitFor(
      () =>
          container.read(projectionProvider).ytmResolving == null &&
          !container.read(projectionProvider).ytmAuth.authImporting,
      'the cleared YouTube Music state',
    );
    state = container.read(projectionProvider);
    expect(state.ytmAuth.signedIn, isTrue);
    expect(state.ytmAuth.authImporting, isFalse);
    expect(state.ytmVideo.available, isFalse);
    expect(state.snapshot!.ytmAuth.signedIn, isTrue);
    expect(state.snapshot!.ytmAuth.authImporting, isFalse);
    expect(state.snapshot!.ytmResolving, isNull);
    expect(state.snapshot!.ytmVideo.available, isFalse);
  });
}
