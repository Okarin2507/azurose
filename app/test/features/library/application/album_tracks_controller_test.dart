/// Album detail paging: an album longer than one bridge page keeps loading (I13).
library;

import 'dart:async';

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/api/bridge_provider.dart';
import 'package:azurose/core/state/projection.dart';
import 'package:azurose/features/library/application/album_tracks_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../../support/fake_bridge.dart';

const String _albumKey = 'Long Album\u001FArtist';

/// Waits for [condition] using microtask turns only.
Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 200; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(Duration.zero);
  }
  fail('timed out waiting for $what');
}

List<TrackRow> _tracks(int count, {String prefix = 'Track'}) =>
    List<TrackRow>.generate(
      count,
      (int i) => TrackRow(
        key: '/music/$i.flac',
        title: '$prefix $i',
        artist: 'Artist',
        album: 'Long Album',
        durationS: 60,
        trackNumber: i + 1,
        discNumber: 1,
      ),
    );

void main() {
  test('an album longer than the bridge page cap pages further', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albumTracks: <String, List<TrackRow>>{_albumKey: _tracks(600)},
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final sub = container.listen(albumTracksProvider(_albumKey), (_, _) {});
    addTearDown(sub.close);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    final AlbumTracksState first = await container.read(
      albumTracksProvider(_albumKey).future,
    );
    expect(first.tracks, hasLength(AlbumTracksController.pageSize));
    expect(first.hasMore, isTrue);

    await container.read(albumTracksProvider(_albumKey).notifier).loadMore();
    final AlbumTracksState full = container
        .read(albumTracksProvider(_albumKey))
        .value!;
    expect(full.tracks, hasLength(600));
    expect(full.hasMore, isFalse);
    expect(full.tracks.last.title, 'Track 599');

    final List<int> offsets = bridge.calls
        .where((BridgeCall call) => call.name == 'tracksPage')
        .map(
          (BridgeCall call) =>
              (call.argument! as Map<String, Object>)['offset']! as int,
        )
        .toList(growable: false);
    expect(offsets, <int>[0, 500]);

    // Everything is loaded: another near-end notification is a no-op.
    await container.read(albumTracksProvider(_albumKey).notifier).loadMore();
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'tracksPage'),
      hasLength(2),
    );
  });

  test('two generation bumps during a deep reload leave one fetch chain and the depth', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albumTracks: <String, List<TrackRow>>{_albumKey: _tracks(1200)},
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    // Keep the provider awake while the page gate blocks, as the album page does by watching it.
    final subscription = container.listen(
      albumTracksProvider(_albumKey),
      (
        AsyncValue<AlbumTracksState>? previous,
        AsyncValue<AlbumTracksState> next,
      ) {},
    );
    addTearDown(subscription.close);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    await container.read(albumTracksProvider(_albumKey).future);
    for (int i = 0; i < 2; i++) {
      await container.read(albumTracksProvider(_albumKey).notifier).loadMore();
    }
    expect(
      container.read(albumTracksProvider(_albumKey)).value!.tracks,
      hasLength(1200),
    );

    int offsetCalls(int offset) => bridge.calls
        .where(
          (BridgeCall call) =>
              call.name == 'tracksPage' &&
              (call.argument! as Map<String, Object>)['offset'] == offset,
        )
        .length;

    final int initial1000 = offsetCalls(1000);
    bridge.trackPageGate = Completer<void>();

    // Generation 2 starts the deep reload and blocks on its second page.
    bridge.setSnapshot(testSnapshot(libraryGeneration: 2));
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 2,
          albumCount: 1,
          trackCount: 1200,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(() => offsetCalls(500) >= 2, 'the generation-2 deep page');

    // Two more bumps while that page is in flight: neither superseded chain may fetch on.
    bridge.setSnapshot(testSnapshot(libraryGeneration: 3));
    bridge.emit(
      const ProjectionEvent(
        seq: 3,
        libraryMeta: LibraryMeta(
          generation: 3,
          albumCount: 1,
          trackCount: 1200,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(() => offsetCalls(500) >= 3, 'the generation-3 deep page');

    bridge.setSnapshot(testSnapshot(libraryGeneration: 4));
    bridge.emit(
      const ProjectionEvent(
        seq: 4,
        libraryMeta: LibraryMeta(
          generation: 4,
          albumCount: 1,
          trackCount: 1200,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(() => offsetCalls(500) >= 4, 'the generation-4 deep page');

    bridge.trackPageGate!.complete();
    await _waitFor(
      () =>
          container.read(albumTracksProvider(_albumKey)).value?.generation ==
              4 &&
          !container.read(albumTracksProvider(_albumKey)).isLoading,
      'the generation-4 reload',
    );

    final AlbumTracksState reloaded = container
        .read(albumTracksProvider(_albumKey))
        .value!;
    expect(reloaded.tracks, hasLength(1200));
    expect(
      offsetCalls(1000),
      initial1000 + 1,
      reason: 'only the newest build fetches past the superseded page',
    );

    // The reload still restores the full depth: no outdated build saved a partial row count.
    bridge.setSnapshot(testSnapshot(libraryGeneration: 5));
    bridge.emit(
      const ProjectionEvent(
        seq: 5,
        libraryMeta: LibraryMeta(
          generation: 5,
          albumCount: 1,
          trackCount: 1200,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(
      () =>
          container.read(albumTracksProvider(_albumKey)).value?.generation ==
              5 &&
          !container.read(albumTracksProvider(_albumKey)).isLoading,
      'the generation-5 reload',
    );
    expect(
      container.read(albumTracksProvider(_albumKey)).value!.tracks,
      hasLength(1200),
    );
    expect(offsetCalls(1000), initial1000 + 2);
  });

  test('a late failed page does not overwrite a fresh reload', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      albumTracks: <String, List<TrackRow>>{_albumKey: _tracks(600)},
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = ProviderContainer(
      overrides: [bridgeProvider.overrideWithValue(bridge)],
    );
    addTearDown(container.dispose);
    final sub = container.listen(albumTracksProvider(_albumKey), (_, _) {});
    addTearDown(sub.close);

    await _waitFor(
      () => container.read(libraryGenerationProvider) == 1,
      'the attach snapshot',
    );
    await container.read(albumTracksProvider(_albumKey).future);

    bridge.trackPageGate = Completer<void>();
    final Future<void> latePage = container
        .read(albumTracksProvider(_albumKey).notifier)
        .loadMore();
    await _waitFor(
      () => bridge.calls.any(
        (BridgeCall call) =>
            call.name == 'tracksPage' &&
            (call.argument! as Map<String, Object>)['offset'] == 500,
      ),
      'the late page request',
    );

    // The user retried: 10 fresh tracks replace the list while the old page is still in flight.
    bridge.albumTracks[_albumKey] = _tracks(10, prefix: 'Fresh');
    await container.read(albumTracksProvider(_albumKey).notifier).refresh();
    expect(
      container.read(albumTracksProvider(_albumKey)).value!.tracks,
      hasLength(10),
    );

    bridge.tracksPageError = StateError('the late page failed');
    bridge.trackPageGate!.complete();
    await latePage;

    final AsyncValue<AlbumTracksState> after = container.read(
      albumTracksProvider(_albumKey),
    );
    expect(after.hasError, isFalse, reason: 'the fresh reload must survive');
    expect(after.value!.tracks, hasLength(10));
    expect(after.value!.tracks.first.title, startsWith('Fresh'));
  });
}
