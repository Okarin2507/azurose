/// Album detail paging: an album longer than one bridge page keeps loading (I13).
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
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

List<TrackRow> _tracks(int count) => List<TrackRow>.generate(
  count,
  (int i) => TrackRow(
    key: '/music/$i.flac',
    title: 'Track $i',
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
}
