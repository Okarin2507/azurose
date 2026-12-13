/// The Artists and Tracks query controllers (WP5.2): toolbar queries reach
/// the bridge, paging appends, and generation 0 never queries.
library;

import 'package:azurose/core/bridge/bridge.dart';
import 'package:azurose/core/bridge/bridge_provider.dart';
import 'package:azurose/features/library/application/artists_controller.dart';
import 'package:azurose/features/library/application/library_playback_controller.dart';
import 'package:azurose/features/library/application/tracks_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../../../support/fake_bridge.dart';

Future<void> _waitFor(bool Function() condition, String what) async {
  for (int i = 0; i < 200; i++) {
    if (condition()) {
      return;
    }
    await Future<void>.delayed(Duration.zero);
  }
  fail('timed out waiting for $what');
}

List<ArtistSummary> _artists(int count) => List<ArtistSummary>.generate(
  count,
  (int i) => ArtistSummary(
    key: 'artist $i',
    name: 'Artist $i',
    albumCount: 1,
    trackCount: 1,
    newestAddedAt: 0,
  ),
);

List<TrackRow> _tracks(int count) => List<TrackRow>.generate(
  count,
  (int i) => TrackRow(
    key: '/music/$i.flac',
    title: 'Track $i',
    artist: 'Artist',
    album: 'Album',
    durationS: 60,
    trackNumber: i + 1,
    discNumber: 1,
  ),
);

ProviderContainer _container(FakeBridge bridge) {
  final ProviderContainer container = ProviderContainer(
    overrides: [bridgeProvider.overrideWithValue(bridge)],
  );
  addTearDown(container.dispose);
  return container;
}

void main() {
  test('artists: generation 0 stays empty, then pages and queries', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 0),
      artists: _artists(150),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);

    await _waitFor(
      () => container.read(artistsProvider).value != null,
      'the pre-load page',
    );
    expect(container.read(artistsProvider).value!.artists, isEmpty);
    expect(
      bridge.calls.where((BridgeCall call) => call.name == 'artistsPage'),
      isEmpty,
      reason: 'generation 0 must not query the empty feed',
    );

    bridge.setSnapshot(testSnapshot(libraryGeneration: 1));
    bridge.emit(
      const ProjectionEvent(
        seq: 2,
        libraryMeta: LibraryMeta(
          generation: 1,
          albumCount: 0,
          trackCount: 0,
          restoredFromBackup: false,
        ),
      ),
    );
    await _waitFor(
      () => container.read(artistsProvider).value?.artists.length == 100,
      'the first artists page',
    );
    await container.read(artistsProvider.notifier).loadMore();
    expect(container.read(artistsProvider).value!.artists, hasLength(150));

    container
        .read(artistsProvider.notifier)
        .setQuery(
          sort: LibrarySort.nameDesc,
          filter: const ArtistFilter(text: 'Artist 7'),
        );
    await _waitFor(
      () => container.read(artistsProvider).value?.filter.text == 'Artist 7',
      'the filtered page',
    );
    final BridgeCall last = bridge.calls.lastWhere(
      (BridgeCall call) => call.name == 'artistsPage',
    );
    final Map<String, Object> argument = last.argument! as Map<String, Object>;
    expect(argument['sort'], LibrarySort.nameDesc);
    expect((argument['filter']! as ArtistFilter).text, 'Artist 7');
  });

  test('tracks: the toolbar query reaches tracksPage(All)', () async {
    final FakeBridge bridge = FakeBridge(
      currentSnapshot: testSnapshot(libraryGeneration: 1),
      libraryTracks: _tracks(3),
    );
    addTearDown(bridge.dispose);
    final ProviderContainer container = _container(bridge);

    await _waitFor(
      () => container.read(tracksProvider).value?.tracks.length == 3,
      'the first tracks page',
    );
    container
        .read(tracksProvider.notifier)
        .setQuery(
          sort: LibrarySort.playsDesc,
          filter: const TrackFilter(hiRes: true),
        );
    await _waitFor(
      () => container.read(tracksProvider).value?.filter.hiRes == true,
      'the filtered tracks page',
    );
    final BridgeCall last = bridge.calls.lastWhere(
      (BridgeCall call) => call.name == 'tracksPage',
    );
    final Map<String, Object> argument = last.argument! as Map<String, Object>;
    final TrackScope scope = argument['scope']! as TrackScope;
    expect(scope.kind, TrackScopeKind.all);
    expect(argument['sort'], LibrarySort.playsDesc);
    expect((argument['filter']! as TrackFilter).hiRes, isTrue);
  });

  test('libraryArtistKey mirrors the engine identity and split set', () {
    expect(libraryArtistKey('  Beyoncé  '), 'beyoncé');
    expect(libraryArtistKey('Mira Vale'), 'mira vale');
    expect(libraryArtistKey('   '), 'unknown artist');
    // Every split_artists separator (ASCII and fullwidth) yields no key.
    for (final String name in <String>[
      'A & B',
      'A＆B',
      'A + B',
      'A, B',
      'A，B',
      'A; B',
      'A；B',
      'A / B',
      'A／B',
      'A、B',
      'A × B',
      'Song (feat. Guest)',
      'Song [ft. Guest]',
      'A FEAT. B',
    ]) {
      expect(libraryArtistKey(name), isNull, reason: name);
    }
  });
}
